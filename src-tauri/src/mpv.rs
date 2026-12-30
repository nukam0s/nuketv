use crate::media_type;
use crate::settings::{get_default_record_path, get_settings};
use crate::types::{AppState, Channel, ChannelHttpHeaders, Settings, Source};
use crate::utils::{find_macos_bin, get_bin};
use crate::{log, sql};
use anyhow::{Context, Result};
use chrono::Local;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use std::{env::consts::OS, io, path::Path, process::Stdio};
use tauri::State;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

#[cfg(unix)]
use tokio::net::UnixStream;
#[cfg(windows)]
use tokio::net::windows::named_pipe::ClientOptions;

const ARG_SAVE_POSITION_ON_QUIT: &str = "--save-position-on-quit";
const ARG_CACHE: &str = "--cache=";
const ARG_NO: &str = "no";
const ARG_RECORD: &str = "--stream-record=";
const ARG_TITLE: &str = "--title=";
const ARG_MSG_LEVEL: &str = "--msg-level=all=error";
const ARG_YTDLP_PATH: &str = "--script-opts=ytdl_hook-ytdl_path=";
const ARG_VOLUME: &str = "--volume=";
const ARG_HTTP_HEADERS: &str = "--http-header-fields=";
const ARG_USER_AGENT: &str = "--user-agent=";
const ARG_IGNORE_SSL: &str = "--ytdl-raw-options=no-check-certificates=True";
const ARG_PREFETCH_PLAYLIST: &str = "--prefetch-playlist=yes";
const ARG_LOOP_PLAYLIST: &str = "--loop-playlist=inf";
const ARG_HWDEC: &str = "--hwdec=auto";
const ARG_GPU_NEXT: &str = "--vo=gpu-next";
const ARG_GPU_PROFILE_HIGH_QUALITY: &str = "--profile=high-quality";
const ARG_NO_RESUME_PLAYBACK: &str = "--no-resume-playback";
const ARG_INPUT_IPC_SERVER: &str = "--input-ipc-server=";
const MPV_BIN_NAME: &str = "mpv";
const YTDLP_BIN_NAME: &str = "yt-dlp";
const HTTP_ORIGIN: &str = "origin:";
const HTTP_REFERRER: &str = "referer:";
const DEFAULT_STALL_TIMEOUT_SECONDS: u64 = 15;
const MIN_STALL_TIMEOUT_SECONDS: u64 = 5;
const MAX_STALL_TIMEOUT_SECONDS: u64 = 120;
const WATCHDOG_POLL_INTERVAL: Duration = Duration::from_secs(1);
const IPC_CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const IPC_REQUEST_TIMEOUT: Duration = Duration::from_millis(500);
const IPC_UNAVAILABLE_GRACE: Duration = Duration::from_secs(10);
const RESTART_DELAY: Duration = Duration::from_secs(1);
const MIN_RESTART_INTERVAL: Duration = Duration::from_secs(5);
const KILL_WAIT_TIMEOUT: Duration = Duration::from_secs(3);
const PROGRESS_EPSILON: f64 = 0.001;
static YTDLP_PATH: LazyLock<String> = LazyLock::new(|| find_macos_bin(YTDLP_BIN_NAME));
static SESSION_COUNTER: AtomicU64 = AtomicU64::new(0);

pub async fn play(
    channel: Channel,
    record: bool,
    record_path: Option<String>,
    state: State<'_, Mutex<AppState>>,
) -> Result<()> {
    eprintln!(
        "{} playing",
        channel.url.as_ref().context("no channel url")?
    );
    let settings = get_settings()?;
    let watchdog = WatchdogConfig::from_settings(&settings);
    let source = channel
        .source_id
        .and_then(|id| {
            sql::get_source_from_id(id)
                .with_context(|| format!("failed to fetch source with id {}", id))
                .ok()
        })
        .or(None);
    let mpv_path = get_bin(MPV_BIN_NAME)?;
    let base_args = get_play_args(&channel, record, record_path, &source, &mpv_path, &settings)?;
    eprintln!("with args: {:?}", base_args);

    if let Some(source) = source.as_ref() {
        _ = crate::utils::handle_max_streams(source, &state)
            .await
            .map_err(|e| log::log(format!("{:?}", e)));
    }

    let ipc_endpoint = if watchdog.auto_restart {
        Some(IpcEndpoint::new(next_session_id()))
    } else {
        None
    };
    let child = spawn_mpv(&mpv_path, &base_args, ipc_endpoint.as_ref())?;
    let token = CancellationToken::new();
    let channel_id = channel.id.context("no channel id")?;
    if let Some(source_id) = source.as_ref().and_then(|s| s.id) {
        _ = crate::utils::insert_play_token(
            source_id,
            channel_id.to_string(),
            token.clone(),
            &state,
        )
        .await
        .map_err(|e| log::log(format!("{:?}", e)));
    }

    let is_livestream = channel.media_type == media_type::LIVESTREAM;
    let result = run_play_session(
        &mpv_path,
        &base_args,
        &channel.name,
        is_livestream,
        child,
        ipc_endpoint,
        &token,
        &watchdog,
    )
    .await;

    if let Some(source_id) = source.as_ref().and_then(|s| s.id) {
        _ = crate::utils::remove_from_play_stop(state, &source_id, &channel_id.to_string())
            .await
            .map_err(|e| log::log(format!("{:?}", e)));
    }
    result
}

pub async fn cancel_play(
    source_id: i64,
    key: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<()> {
    log::log(format!("Cancelling play for channel: {}", key));
    let token = crate::utils::remove_from_play_stop(state, &source_id, &key).await?;
    let token = token.context("no channel found")?;
    token.cancel();
    Ok(())
}

struct WatchdogConfig {
    auto_restart: bool,
    stall_timeout: Duration,
}

impl WatchdogConfig {
    fn from_settings(settings: &Settings) -> Self {
        let auto_restart = settings.auto_restart_stalled_stream.unwrap_or(true);
        let timeout_seconds = settings
            .stall_timeout_seconds
            .unwrap_or(DEFAULT_STALL_TIMEOUT_SECONDS)
            .clamp(MIN_STALL_TIMEOUT_SECONDS, MAX_STALL_TIMEOUT_SECONDS);
        Self {
            auto_restart,
            stall_timeout: Duration::from_secs(timeout_seconds),
        }
    }
}

fn next_session_id() -> u64 {
    SESSION_COUNTER.fetch_add(1, Ordering::Relaxed)
}

fn make_ipc_endpoint(session_id: u64) -> String {
    let pid = std::process::id();
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\nuketv-mpv-{pid}-{session_id}")
    }
    #[cfg(not(windows))]
    {
        let name = format!("nuketv-mpv-{pid}-{session_id}.sock");
        let mut dir = std::env::temp_dir();
        if dir.join(&name).to_string_lossy().len() > 100 {
            dir = std::path::PathBuf::from("/tmp");
        }
        dir.join(name).to_string_lossy().to_string()
    }
}

struct IpcEndpoint {
    path: String,
}

impl IpcEndpoint {
    fn new(session_id: u64) -> Self {
        let path = make_ipc_endpoint(session_id);
        #[cfg(not(windows))]
        {
            // Remove a stale socket left behind by a previous crashed run.
            let _ = std::fs::remove_file(&path);
        }
        Self { path }
    }

    fn arg(&self) -> String {
        format!("{ARG_INPUT_IPC_SERVER}{}", self.path)
    }
}

impl Drop for IpcEndpoint {
    fn drop(&mut self) {
        #[cfg(not(windows))]
        {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(windows)]
type IpcStream = tokio::net::windows::named_pipe::NamedPipeClient;
#[cfg(unix)]
type IpcStream = UnixStream;

#[cfg(windows)]
async fn connect_ipc(path: &str) -> io::Result<IpcStream> {
    ClientOptions::new().open(path)
}

#[cfg(unix)]
async fn connect_ipc(path: &str) -> io::Result<IpcStream> {
    UnixStream::connect(path).await
}

struct MpvIpc {
    reader: BufReader<IpcStream>,
    next_request_id: u64,
}

impl MpvIpc {
    fn new(stream: IpcStream) -> Self {
        Self {
            reader: BufReader::new(stream),
            next_request_id: 0,
        }
    }

    async fn get_property(&mut self, name: &str) -> io::Result<Option<serde_json::Value>> {
        self.next_request_id = self.next_request_id.wrapping_add(1);
        let request_id = self.next_request_id;
        let command = serde_json::json!({
            "command": ["get_property", name],
            "request_id": request_id,
        });
        let mut payload = serde_json::to_vec(&command)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        payload.push(b'\n');
        let stream = self.reader.get_mut();
        stream.write_all(&payload).await?;
        stream.flush().await?;

        let mut line = String::new();
        for _ in 0..8 {
            line.clear();
            if self.reader.read_line(&mut line).await? == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "mpv IPC connection closed",
                ));
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
                continue;
            };
            match value.get("request_id").and_then(|id| id.as_u64()) {
                Some(id) if id != request_id => continue,
                None => {
                    // Ignore asynchronous events; only accept response objects.
                    if value.get("event").is_some() || value.get("error").is_none() {
                        continue;
                    }
                }
                _ => {}
            }
            let error = value.get("error").and_then(|e| e.as_str()).unwrap_or("");
            if error != "success" {
                return Ok(None);
            }
            return Ok(value.get("data").cloned());
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "mpv IPC response did not match request",
        ))
    }
}

async fn ipc_request(ipc: &mut MpvIpc, name: &str) -> io::Result<Option<serde_json::Value>> {
    match tokio::time::timeout(IPC_REQUEST_TIMEOUT, ipc.get_property(name)).await {
        Ok(result) => result,
        Err(_) => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "mpv IPC request timed out",
        )),
    }
}

#[derive(Default)]
struct PlaybackStatus {
    time_pos: Option<f64>,
    paused: bool,
    paused_for_cache: bool,
    eof_reached: bool,
}

async fn poll_playback_status(ipc: &mut MpvIpc) -> io::Result<PlaybackStatus> {
    let mut status = PlaybackStatus::default();
    if let Some(data) = ipc_request(ipc, "time-pos").await? {
        status.time_pos = data.as_f64();
    }
    if let Some(data) = ipc_request(ipc, "pause").await? {
        status.paused = data.as_bool().unwrap_or(false);
    }
    if let Some(data) = ipc_request(ipc, "paused-for-cache").await? {
        status.paused_for_cache = data.as_bool().unwrap_or(false);
    }
    if let Some(data) = ipc_request(ipc, "eof-reached").await? {
        status.eof_reached = data.as_bool().unwrap_or(false);
    }
    Ok(status)
}

fn spawn_mpv(
    mpv_path: &str,
    base_args: &[String],
    ipc_endpoint: Option<&IpcEndpoint>,
) -> Result<Child> {
    let mut args = base_args.to_vec();
    if let Some(endpoint) = ipc_endpoint {
        args.push(endpoint.arg());
    }
    Command::new(mpv_path)
        .args(args)
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("failed to launch mpv at '{}'", mpv_path))
}

async fn kill_child(child: &mut Child) {
    let _ = child.start_kill();
    let _ = tokio::time::timeout(KILL_WAIT_TIMEOUT, child.wait()).await;
}

async fn read_child_error(child: &mut Child) -> Result<()> {
    let stdout = child.stdout.take();
    let Some(stdout) = stdout else {
        return Ok(());
    };
    let mut error = String::new();
    let mut lines = BufReader::new(stdout).lines();
    let mut first = true;
    while let Some(line) = lines.next_line().await? {
        error += &line;
        if !first {
            error += "\n";
        } else {
            first = false;
        }
    }
    if error != "" {
        Err(anyhow::anyhow!(error))
    } else {
        Err(anyhow::anyhow!("Mpv encountered an unknown error"))
    }
}

async fn run_play_session(
    mpv_path: &str,
    base_args: &[String],
    channel_name: &str,
    is_livestream: bool,
    mut child: Child,
    mut endpoint: Option<IpcEndpoint>,
    token: &CancellationToken,
    watchdog: &WatchdogConfig,
) -> Result<()> {
    let mut ipc: Option<MpvIpc> = None;
    let mut ipc_ever_connected = false;
    let mut ipc_watchdog_disabled = false;
    let mut child_spawned_at = Instant::now();
    let mut last_progress_at = child_spawned_at;
    let mut last_time_pos: Option<f64> = None;
    let mut restart_count: u32 = 0;
    let mut last_restart_at: Option<Instant> = None;

    let mut ticker = tokio::time::interval(WATCHDOG_POLL_INTERVAL);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    ticker.tick().await;

    loop {
        tokio::select! {
            biased;
            _ = token.cancelled() => {
                kill_child(&mut child).await;
                return Ok(());
            }
            exit_status = child.wait() => {
                let exit_status = exit_status?;
                if exit_status.success() {
                    return Ok(());
                }
                return read_child_error(&mut child).await;
            }
            _ = ticker.tick(), if watchdog.auto_restart && !ipc_watchdog_disabled => {
                let now = Instant::now();
                if ipc.is_none() {
                    if let Some(ep) = endpoint.as_ref() {
                        if let Ok(Ok(stream)) =
                            tokio::time::timeout(IPC_CONNECT_TIMEOUT, connect_ipc(&ep.path)).await
                        {
                            ipc = Some(MpvIpc::new(stream));
                            ipc_ever_connected = true;
                        }
                    }
                }

                let polled = if let Some(client) = ipc.as_mut() {
                    Some(poll_playback_status(client).await)
                } else {
                    None
                };

                let status = match polled {
                    Some(Ok(status)) => Some(status),
                    Some(Err(e)) => {
                        log::log(format!(
                            "mpv IPC error for channel '{}': {}",
                            channel_name, e
                        ));
                        ipc = None;
                        None
                    }
                    None => None,
                };

                let status = match status {
                    Some(status) => status,
                    None => {
                        if !ipc_ever_connected {
                            if now.duration_since(child_spawned_at) >= IPC_UNAVAILABLE_GRACE {
                                log::log(format!(
                                    "mpv IPC unavailable for channel '{}'; stall auto-restart disabled for this session",
                                    channel_name
                                ));
                                ipc_watchdog_disabled = true;
                            }
                            continue;
                        }
                        // IPC previously worked and is currently unavailable: let the
                        // stall timer decide whether the mpv process is wedged.
                        PlaybackStatus::default()
                    }
                };

                if status.eof_reached && !is_livestream {
                    last_progress_at = now;
                    last_time_pos = status.time_pos;
                    continue;
                }
                if status.paused {
                    last_progress_at = now;
                    last_time_pos = status.time_pos;
                    continue;
                }
                if let Some(time_pos) = status.time_pos {
                    let advanced = last_time_pos
                        .map(|last| (time_pos - last).abs() > PROGRESS_EPSILON)
                        .unwrap_or(true);
                    if advanced {
                        last_progress_at = now;
                    }
                    last_time_pos = Some(time_pos);
                }

                let stalled_for = now.duration_since(last_progress_at);
                if stalled_for < watchdog.stall_timeout {
                    continue;
                }
                if let Some(last_restart) = last_restart_at {
                    if last_restart.elapsed() < MIN_RESTART_INTERVAL {
                        continue;
                    }
                }

                log::log(format!(
                    "mpv stream stalled for channel '{}': no playback progress for {:.1}s (time-pos={:?}, paused-for-cache={}); restarting (restart #{})",
                    channel_name,
                    stalled_for.as_secs_f64(),
                    status.time_pos,
                    status.paused_for_cache,
                    restart_count + 1
                ));

                ipc = None;
                kill_child(&mut child).await;
                drop(endpoint.take());

                let cooldown = last_restart_at
                    .map(|t| MIN_RESTART_INTERVAL.saturating_sub(t.elapsed()))
                    .unwrap_or(Duration::ZERO);
                let delay = RESTART_DELAY.max(cooldown);
                tokio::select! {
                    _ = token.cancelled() => {
                        return Ok(());
                    }
                    _ = tokio::time::sleep(delay) => {}
                }
                if token.is_cancelled() {
                    return Ok(());
                }

                let new_endpoint = IpcEndpoint::new(next_session_id());
                let new_child = match spawn_mpv(mpv_path, base_args, Some(&new_endpoint)) {
                    Ok(child) => child,
                    Err(e) => {
                        log::log(format!(
                            "failed to restart mpv for channel '{}': {:?}",
                            channel_name, e
                        ));
                        return Err(e);
                    }
                };
                child = new_child;
                endpoint = Some(new_endpoint);
                restart_count = restart_count.saturating_add(1);
                last_restart_at = Some(Instant::now());
                child_spawned_at = Instant::now();
                last_progress_at = child_spawned_at;
                last_time_pos = None;
                ipc_ever_connected = false;
                ipc_watchdog_disabled = false;
                ticker.reset();
                log::log(format!(
                    "mpv restarted for channel '{}' (restart #{})",
                    channel_name, restart_count
                ));
            }
        }
    }
}

fn get_play_args(
    channel: &Channel,
    record: bool,
    record_path: Option<String>,
    source: &Option<Source>,
    mpv_path: &str,
    settings: &Settings,
) -> Result<Vec<String>> {
    let mut args = Vec::new();
    let headers = sql::get_channel_headers_by_id(channel.id.context("no channel id?")?)?;
    args.push(channel.url.clone().context("no url")?);
    if channel.episode_num.is_some() {
        for url in sql::find_all_episodes_after(channel)? {
            args.push(url);
        }
        args.push(ARG_NO_RESUME_PLAYBACK.to_string());
    }
    if channel.media_type != media_type::LIVESTREAM {
        args.push(ARG_SAVE_POSITION_ON_QUIT.to_string());
    }
    if settings.use_stream_caching == Some(false) {
        let stream_caching_arg = format!("{ARG_CACHE}{ARG_NO}",);
        args.push(stream_caching_arg);
    }
    if settings.enable_hwdec.unwrap_or(true) {
        args.push(ARG_HWDEC.to_string());
    }
    if settings.enable_gpu.unwrap_or(false) {
        args.push(ARG_GPU_NEXT.to_string());
        args.push(ARG_GPU_PROFILE_HIGH_QUALITY.to_string());
    }
    if record {
        let path = if let Some(p) = record_path {
            p
        } else if let Some(p) = settings.recording_path.clone().map(get_path) {
            p
        } else {
            get_path(get_default_record_path()?)
        };
        args.push(format!("{ARG_RECORD}{path}"));
    }
    if OS == "macos" && mpv_path != MPV_BIN_NAME {
        args.push(format!("{}{}", ARG_YTDLP_PATH, *YTDLP_PATH));
    }
    args.push(format!("{}{}", ARG_TITLE, channel.name));
    args.push(ARG_MSG_LEVEL.to_string());
    if channel.media_type == media_type::LIVESTREAM {
        args.push(ARG_PREFETCH_PLAYLIST.to_string());
        args.push(ARG_LOOP_PLAYLIST.to_string());
    }
    if let Some(volume) = settings.volume {
        args.push(format!("{ARG_VOLUME}{volume}"));
    }
    if headers.is_some() || source.is_some() {
        set_headers(headers, &mut args, source);
    }
    if let Some(mpv_params) = settings.mpv_params.as_deref() {
        #[cfg(not(target_os = "windows"))]
        let mut params = shell_words::split(mpv_params)?;
        #[cfg(target_os = "windows")]
        let mut params = winsplit::split(mpv_params);
        args.append(&mut params);
    }
    Ok(args)
}

fn set_headers(
    headers: Option<ChannelHttpHeaders>,
    args: &mut Vec<String>,
    source: &Option<Source>,
) {
    let headers = headers.unwrap_or_default();
    let mut headers_vec: Vec<String> = Vec::with_capacity(2);
    if let Some(origin) = headers.http_origin {
        headers_vec.push(format!("{HTTP_ORIGIN}{origin}"));
    }
    if let Some(referrer) = headers.referrer {
        headers_vec.push(format!("{HTTP_REFERRER}{referrer}"));
    }
    if let Some(user_agent) = headers
        .user_agent
        .or_else(|| source.as_ref().and_then(|f| f.stream_user_agent.clone()))
    {
        args.push(format!("{ARG_USER_AGENT}{user_agent}"));
    }
    if let Some(ignore_ssl) = headers.ignore_ssl {
        if ignore_ssl == true {
            args.push(ARG_IGNORE_SSL.to_string());
        }
    }
    if headers_vec.len() > 0 {
        let headers = headers_vec.join(",");
        args.push(format!("{ARG_HTTP_HEADERS}{headers}"));
    }
}

fn get_path(path_str: String) -> String {
    let path = Path::new(&path_str);
    let path = path.join(get_file_name());
    return path.to_string_lossy().to_string();
}

fn get_file_name() -> String {
    let current_time = Local::now();
    let formatted_time = current_time.format("%Y-%m-%d-%H-%M-%S").to_string();
    format!("{formatted_time}.mp4")
}
