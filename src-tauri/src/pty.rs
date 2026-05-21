use dashmap::DashMap;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

const MAX_SESSIONS: usize = 64;
// 256KB cap per pty_write — 1MB IPC frames thrash the xterm buffer and
// produce visible paste-jank. Bracketed paste sends one big payload anyway,
// so the practical cap is the size of a single clipboard transaction.
const MAX_WRITE_BYTES: usize = 256 * 1024;
const READ_BUFFER_BYTES: usize = 128 * 1024;
const EMIT_FLUSH_BYTES: usize = 8 * 1024;
const EMIT_FLUSH_INTERVAL: Duration = Duration::from_millis(4);
const LEFTOVER_BYTES_CAP: usize = 4 * READ_BUFFER_BYTES;

// Caps on spawn-args to fail fast on malicious / corrupt configs. The
// Windows environment block has a hard ~32KB limit, so unbounded
// `env: HashMap<String,String>` from user TOML is a real OOM/crash vector
// — refuse before openpty allocates.
const MAX_ENV_VARS: usize = 128;
const MAX_ENV_KEY_BYTES: usize = 256;
const MAX_ENV_VALUE_BYTES: usize = 8 * 1024;
const MAX_SHELL_ARGS: usize = 64;
const MAX_SHELL_ARG_BYTES: usize = 8 * 1024;
const MAX_CWD_BYTES: usize = 4 * 1024;

/// Setup script injected for PowerShell sessions. Runs once at startup, then
/// `-NoExit` keeps the shell interactive. We iterate ALL four `$PROFILE`
/// variants so users with prompts/aliases under AllHosts also get them
/// loaded. Errors (Restricted execution policy, missing file) are swallowed
/// silently — Restricted detection happens separately via a warning event.
///
/// CRITICAL: do NOT wrap the body in `& { ... }`. A script-block invocation
/// creates a child scope, so any `function prompt { … }` defined by the
/// dot-sourced profile (Starship, Oh-My-Posh, custom prompts) lives in the
/// block scope and DIES the moment we return — leaving the user with the
/// default `PS C:\…>` prompt. Top-level statements under `-Command` run
/// in the global scope, so dot-sourcing here mirrors a normal interactive
/// pwsh launch.
///
/// SECURITY: this string is hardcoded and passed verbatim to `-Command`.
/// Never `format!()` user-supplied data into it — PowerShell `-Command`
/// is shell-interpreted, so `; rm -r ~` inside an interpolated string
/// would execute. If future profiles need per-session script injection,
/// write the snippet to a temp `.ps1` and invoke via `-File <path>` — that
/// path is treated as a literal filename, not a script body.
const POWERSHELL_SETUP: &str = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; \
    $OutputEncoding=[Text.Encoding]::UTF8; \
    foreach ($p in $PROFILE.AllUsersAllHosts,$PROFILE.AllUsersCurrentHost,$PROFILE.CurrentUserAllHosts,$PROFILE.CurrentUserCurrentHost) { \
        try { if (Test-Path $p) { . $p } } catch {} \
    }";

pub struct PtySession {
    pub master: Mutex<Box<dyn portable_pty::MasterPty + Send>>,
    pub writer: Mutex<Box<dyn Write + Send>>,
    pub child: Mutex<Box<dyn portable_pty::Child + Send + Sync>>,
    // Held for its Drop side-effect: closing the Job Object handle terminates
    // every process assigned to it (the shell and all its grandchildren).
    #[cfg(windows)]
    #[allow(dead_code)]
    pub job: windows_job::JobHandle,
    #[cfg(windows)]
    pub child_pid: Option<u32>,
    /// Whether the Job Object attach succeeded. When false we fall back to
    /// `taskkill /T /F /PID` on cleanup; otherwise the job handle does the
    /// work and we skip the extra process spawn.
    #[cfg(windows)]
    #[allow(dead_code)]
    pub job_attached: bool,
}

enum SessionEntry {
    Starting,
    Running(Arc<PtySession>),
}

type SessionMap = DashMap<String, SessionEntry>;

#[derive(Default)]
pub struct PtyManager {
    sessions: Arc<SessionMap>,
    /// Set by `kill_all` on app shutdown. Reader threads check this at the
    /// top of every iteration and bail before the Tauri runtime is torn
    /// down — avoids `app.emit()` racing against a half-dropped event
    /// manager (which `emit().is_err()` alone doesn't always catch).
    shutting_down: Arc<AtomicBool>,
}

/// RAII guard so a panic mid-`wait_child` (or any other reader-thread step)
/// still removes the session from the map. Without this, an emit-time
/// panic would leave the `SessionEntry::Running` Arc and its `JobHandle`
/// stuck in the map, eventually starving `MAX_SESSIONS`.
struct SessionCleanup {
    sessions: Arc<SessionMap>,
    id: String,
}

impl Drop for SessionCleanup {
    fn drop(&mut self) {
        remove_session(&self.sessions, &self.id);
    }
}

impl Drop for PtyManager {
    fn drop(&mut self) {
        // If the app exits via a path that didn't go through `kill_all`
        // (panic in setup, fatal runtime error), the reader threads are
        // still mid-emit. Flip the shutdown flag here too so they bail at
        // the next loop iteration before touching a half-dropped runtime.
        self.shutting_down.store(true, Ordering::Release);

        // Snapshot the sessions first to avoid holding the shard lock while
        // taking a child mutex.
        let to_kill: Vec<Arc<PtySession>> = self
            .sessions
            .iter()
            .filter_map(|e| match e.value() {
                SessionEntry::Running(s) => Some(Arc::clone(s)),
                SessionEntry::Starting => None,
            })
            .collect();
        for session in to_kill {
            if let Ok(mut child) = session.child.lock() {
                let _ = child.kill();
            }
        }
    }
}

impl PtyManager {
    pub fn kill_all(&self) {
        // Signal reader threads to stop emitting BEFORE we kill children.
        // The reader will see EOF on the pty read shortly after; if it's
        // mid-iteration when the runtime teardown begins, the AtomicBool
        // check at the top of the loop catches that case too.
        self.shutting_down.store(true, Ordering::Release);

        let to_kill: Vec<Arc<PtySession>> = self
            .sessions
            .iter()
            .filter_map(|e| match e.value() {
                SessionEntry::Running(s) => Some(Arc::clone(s)),
                SessionEntry::Starting => None,
            })
            .collect();

        // Collect PIDs that need taskkill BEFORE we start killing children —
        // we want them in parallel so app close doesn't stall on AV scan
        // (Defender real-time can add 200–800ms per Command::spawn).
        #[cfg(windows)]
        let pids_for_taskkill: Vec<u32> = to_kill
            .iter()
            .filter(|s| !s.job_attached)
            .filter_map(|s| s.child_pid)
            .collect();

        for session in &to_kill {
            if let Ok(mut child) = session.child.lock() {
                let _ = child.kill();
            }
        }

        #[cfg(windows)]
        pids_for_taskkill.into_par_iter().for_each(|pid| {
            let _ = run_taskkill_silently(pid);
        });
    }
}

#[cfg(windows)]
fn run_taskkill_silently(pid: u32) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW = 0x08000000 — suppresses the conhost flash that
    // normally appears when launching a console subprocess from a windowed
    // application.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}

#[derive(Deserialize)]
pub struct SpawnArgs {
    #[serde(default)]
    pub id: Option<String>,
    pub cols: u16,
    pub rows: u16,
    #[serde(default)]
    pub shell: Option<String>,
    #[serde(default)]
    pub shell_args: Option<Vec<String>>,
    #[serde(default)]
    pub cwd: Option<String>,
    /// Extra env vars merged into the spawned process. Lets profiles
    /// declare `WSLENV=...`, `STARSHIP_CONFIG=...`, etc. without baking
    /// them into the global `config.toml`.
    #[serde(default)]
    pub env: Option<std::collections::HashMap<String, String>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitPayload {
    pub code: Option<u32>,
    pub success: bool,
    pub error: Option<String>,
}

fn lock_mutex<'a, T>(mutex: &'a Mutex<T>, name: &str) -> Result<MutexGuard<'a, T>, String> {
    mutex.lock().map_err(|_| format!("{name} lock poisoned"))
}

fn lock_or_log<'a, T>(mutex: &'a Mutex<T>, name: &str) -> Option<MutexGuard<'a, T>> {
    match mutex.lock() {
        Ok(guard) => Some(guard),
        Err(_) => {
            eprintln!("[toorin] {name} lock poisoned");
            None
        }
    }
}

fn pty_size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.max(1),
        cols: cols.max(1),
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// Drains as much UTF-8 as is currently decodable from `pending` and returns
/// it as a `String`. See behaviour matrix in module tests.
fn take_decodable_chunk(pending: &mut Vec<u8>) -> Option<String> {
    if pending.is_empty() {
        return None;
    }

    match std::str::from_utf8(pending) {
        Ok(_) => {
            let bytes = std::mem::take(pending);
            // SAFETY: from_utf8 above validated the whole buffer.
            Some(unsafe { String::from_utf8_unchecked(bytes) })
        }
        Err(err) => match err.error_len() {
            Some(invalid_len) => {
                let valid = err.valid_up_to();
                if valid == 0 {
                    // The buffer STARTS with an invalid byte. Any "valid"
                    // bytes after it have no meaningful UTF-8 framing
                    // anchor — drain the entire buffer lossy. This matches
                    // how interactive shells expect torn binary output to
                    // surface (one chunk, not many tiny replacement
                    // glyphs followed by orphaned ASCII).
                    let bytes = std::mem::take(pending);
                    Some(String::from_utf8_lossy(&bytes).into_owned())
                } else {
                    // Valid prefix exists. Take it + the whole adjacent
                    // invalid run, but leave any later valid UTF-8 in
                    // place so it round-trips through a single decode.
                    // `split_off` is O(tail) instead of `drain(..).collect()`'s
                    // O(head) memcpy — for large bursts this saves time.
                    let mut split = valid + invalid_len;
                    while split < pending.len() {
                        match std::str::from_utf8(&pending[split..]) {
                            Err(e2) if e2.valid_up_to() == 0 => match e2.error_len() {
                                Some(more) => split += more,
                                None => break,
                            },
                            _ => break,
                        }
                    }
                    let tail = pending.split_off(split);
                    let head = std::mem::replace(pending, tail);
                    Some(String::from_utf8_lossy(&head).into_owned())
                }
            }
            None => {
                let valid = err.valid_up_to();
                if valid > 0 {
                    let tail = pending.split_off(valid);
                    let head = std::mem::replace(pending, tail);
                    // SAFETY: bytes [0..valid_up_to] are valid UTF-8.
                    Some(unsafe { String::from_utf8_unchecked(head) })
                } else if pending.len() >= 4 {
                    let bytes = std::mem::take(pending);
                    Some(String::from_utf8_lossy(&bytes).into_owned())
                } else {
                    None
                }
            }
        },
    }
}

/// Drains every currently-decodable chunk from `pending` into a single
/// pre-sized String. One String allocation regardless of how many decode
/// passes the buffer needs.
fn drain_all_decodable(pending: &mut Vec<u8>) -> Option<String> {
    if pending.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(pending.len());
    while let Some(chunk) = take_decodable_chunk(pending) {
        out.push_str(&chunk);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Force-drain everything in `pending`, including a partial UTF-8 prefix at
/// the tail (rendered lossy). Used on the time-based flush so single
/// keystrokes can't stall waiting for a 4-byte buffer.
fn force_drain_lossy(pending: &mut Vec<u8>) -> Option<String> {
    if pending.is_empty() {
        return None;
    }
    let bytes = std::mem::take(pending);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn session_id(id: Option<String>) -> Result<String, String> {
    match id {
        Some(id) => {
            let id = id.trim();
            if id.is_empty() {
                return Err("session id is empty".to_string());
            }
            if id.len() > 128 {
                return Err("session id is too long".to_string());
            }
            if !id
                .as_bytes()
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            {
                return Err("session id contains unsupported characters".to_string());
            }
            Ok(id.to_string())
        }
        None => Ok(uuid::Uuid::new_v4().to_string()),
    }
}

fn get_session(manager: &PtyManager, id: &str) -> Result<Arc<PtySession>, String> {
    let entry = manager
        .sessions
        .get(id)
        .ok_or_else(|| "session not found".to_string())?;
    match entry.value() {
        SessionEntry::Running(session) => Ok(Arc::clone(session)),
        SessionEntry::Starting => Err("session is still starting".to_string()),
    }
}

fn reserve_session(sessions: &SessionMap, id: &str) -> Result<(), String> {
    if sessions.len() >= MAX_SESSIONS {
        return Err(format!("session limit reached ({MAX_SESSIONS})"));
    }
    use dashmap::mapref::entry::Entry;
    match sessions.entry(id.to_string()) {
        Entry::Vacant(v) => {
            v.insert(SessionEntry::Starting);
            // TOCTOU re-check: between the `len() >= MAX` test above and
            // this insert, another spawn could have raced past us. If
            // we just blew through the cap, back the insert out and
            // surface the error. The cap is `>=` rather than `>` so an
            // exact-at-limit double-spawn still gets rejected.
            if sessions.len() > MAX_SESSIONS {
                sessions.remove(id);
                return Err(format!("session limit reached ({MAX_SESSIONS})"));
            }
            Ok(())
        }
        Entry::Occupied(_) => Err("session already exists".to_string()),
    }
}

fn release_reservation(sessions: &SessionMap, id: &str) {
    sessions.remove_if(id, |_, entry| matches!(entry, SessionEntry::Starting));
}

fn finish_session_start(
    sessions: &SessionMap,
    id: &str,
    session: Arc<PtySession>,
) -> Result<(), String> {
    use dashmap::mapref::entry::Entry;
    match sessions.entry(id.to_string()) {
        Entry::Occupied(mut e) => match e.get() {
            SessionEntry::Starting => {
                e.insert(SessionEntry::Running(session));
                Ok(())
            }
            SessionEntry::Running(_) => Err("session already exists".to_string()),
        },
        Entry::Vacant(_) => Err("session reservation was removed".to_string()),
    }
}

fn remove_session(sessions: &SessionMap, id: &str) {
    sessions.remove(id);
}

fn wait_child(session: &PtySession) -> ExitPayload {
    let Some(mut child) = lock_or_log(&session.child, "pty child") else {
        return ExitPayload {
            code: None,
            success: false,
            error: Some("pty child lock poisoned".to_string()),
        };
    };

    match child.wait() {
        Ok(status) => ExitPayload {
            code: Some(status.exit_code()),
            success: status.success(),
            error: None,
        },
        Err(err) => ExitPayload {
            code: None,
            success: false,
            error: Some(err.to_string()),
        },
    }
}

/// Resolves the shell path. Normalises forward slashes to backslashes on
/// Windows so `C:/path/foo` works as well as `C:\path\foo`.
fn resolve_shell(shell: &str) -> Result<std::path::PathBuf, String> {
    #[cfg(windows)]
    let normalised: String = shell.replace('/', "\\");
    #[cfg(not(windows))]
    let normalised: String = shell.to_string();

    let has_sep = normalised.contains(std::path::MAIN_SEPARATOR);
    if has_sep {
        return Ok(std::path::PathBuf::from(normalised));
    }
    which::which(&normalised).map_err(|e| format!("shell {shell:?} not found in PATH: {e}"))
}

#[derive(Copy, Clone)]
enum ShellKind {
    PowerShell,
    Cmd,
    Wsl,
    Other,
}

fn classify_shell(shell: &std::path::Path) -> ShellKind {
    match shell.file_stem().and_then(|n| n.to_str()) {
        Some(name) => {
            let lc = name.to_ascii_lowercase();
            // Accept pwsh, pwsh-preview, pwsh-7.4, powershell, powershell_ise.
            if lc.starts_with("pwsh") || lc.starts_with("powershell") {
                ShellKind::PowerShell
            } else if lc == "cmd" {
                ShellKind::Cmd
            } else if lc == "wsl" {
                ShellKind::Wsl
            } else {
                ShellKind::Other
            }
        }
        None => ShellKind::Other,
    }
}

/// Returns true if `arg` matches a PowerShell parameter `param` allowing the
/// PS-style minimum unambiguous prefix.
fn ps_arg_matches(arg: &str, param: &str) -> bool {
    let stripped = arg
        .strip_prefix("--")
        .or_else(|| arg.strip_prefix('-'))
        .unwrap_or(arg);
    if stripped.is_empty() {
        return false;
    }
    let stripped = stripped.split(':').next().unwrap_or(stripped);
    if stripped.len() > param.len() {
        return false;
    }
    stripped.eq_ignore_ascii_case(&param[..stripped.len()])
}

fn ps_args_already_set_command(args: &[String]) -> bool {
    args.iter().any(|a| {
        ps_arg_matches(a, "Command")
            || ps_arg_matches(a, "EncodedCommand")
            || ps_arg_matches(a, "File")
    })
}

fn ps_args_already_set_noexit(args: &[String]) -> bool {
    args.iter().any(|a| ps_arg_matches(a, "NoExit"))
}

fn build_command(
    shell_path: &std::path::Path,
    user_args: &[String],
    cwd: Option<&str>,
    extra_env: Option<&std::collections::HashMap<String, String>>,
    session_id: &str,
) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(shell_path);
    let kind = classify_shell(shell_path);

    match kind {
        ShellKind::PowerShell => {
            for arg in user_args {
                cmd.arg(arg);
            }
            if !ps_args_already_set_command(user_args) {
                if !ps_args_already_set_noexit(user_args) {
                    cmd.arg("-NoExit");
                }
                cmd.arg("-Command");
                cmd.arg(POWERSHELL_SETUP);
            }
        }
        ShellKind::Cmd => {
            // cmd.exe defaults to OEM codepage. Inject chcp 65001 via /k.
            // `@` prefix silences the `Active code page: 65001` line on
            // builds that re-emit it; `>nul` covers normal cmd.exe.
            let has_k = user_args
                .iter()
                .any(|a| a.eq_ignore_ascii_case("/k") || a.eq_ignore_ascii_case("/c"));
            if !has_k {
                cmd.arg("/k");
                cmd.arg("@chcp 65001>nul");
            }
            for arg in user_args {
                cmd.arg(arg);
            }
        }
        ShellKind::Wsl => {
            for arg in user_args {
                cmd.arg(arg);
            }
            // WSLENV tells wsl.exe which host env vars to expose to the
            // distro. We push LANG/LC_ALL through with the `/u` upcase flag
            // so distros default to UTF-8 even when /etc/locale.gen omits
            // en_US.UTF-8.
            cmd.env("WSLENV", "LANG/u:LC_ALL/u");
            cmd.env("LANG", "C.UTF-8");
            cmd.env("LC_ALL", "C.UTF-8");
        }
        ShellKind::Other => {
            for arg in user_args {
                cmd.arg(arg);
            }
        }
    }

    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "toorin");
    cmd.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    cmd.env("WT_SESSION", session_id);

    // Profile-supplied env overrides — applied LAST so user values win over
    // toorin's defaults. Lets profiles set STARSHIP_CONFIG, WSLENV
    // additions, NO_COLOR, etc. without recompiling.
    if let Some(env) = extra_env {
        for (k, v) in env {
            cmd.env(k, v);
        }
    }

    let resolved_cwd: Option<std::path::PathBuf> = if let Some(cwd) = cwd {
        let p = std::path::Path::new(cwd);
        if p.is_dir() {
            Some(p.to_path_buf())
        } else {
            None
        }
    } else {
        None
    };
    if let Some(p) = resolved_cwd {
        cmd.cwd(p);
    } else if let Some(home) = dirs_home() {
        cmd.cwd(home);
    }

    cmd
}

#[cfg(windows)]
fn dirs_home() -> Option<std::path::PathBuf> {
    std::env::var_os("USERPROFILE").map(std::path::PathBuf::from)
}

#[cfg(not(windows))]
fn dirs_home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}

/// Validates a SpawnArgs payload against hard caps. Catches accidental
/// config-bloat (1MB STARSHIP_CONFIG, 10k env entries) before we hit
/// openpty / spawn_command, which would otherwise OOM or leak FDs.
fn validate_spawn_args(args: &SpawnArgs) -> Result<(), String> {
    if let Some(env) = &args.env {
        if env.len() > MAX_ENV_VARS {
            return Err(format!(
                "env: too many entries ({} > {MAX_ENV_VARS})",
                env.len()
            ));
        }
        for (k, v) in env {
            if k.is_empty() || k.len() > MAX_ENV_KEY_BYTES {
                return Err(format!("env: key length out of range ({})", k.len()));
            }
            if k.contains('\0') || k.contains('=') {
                return Err("env: key contains null or '='".to_string());
            }
            if v.len() > MAX_ENV_VALUE_BYTES {
                return Err(format!(
                    "env: value for {k:?} exceeds {MAX_ENV_VALUE_BYTES} bytes"
                ));
            }
            if v.contains('\0') {
                return Err(format!("env: value for {k:?} contains null"));
            }
        }
    }
    if let Some(shell_args) = &args.shell_args {
        if shell_args.len() > MAX_SHELL_ARGS {
            return Err(format!(
                "shell_args: too many ({} > {MAX_SHELL_ARGS})",
                shell_args.len()
            ));
        }
        for a in shell_args {
            if a.len() > MAX_SHELL_ARG_BYTES {
                return Err(format!(
                    "shell_args: argument exceeds {MAX_SHELL_ARG_BYTES} bytes"
                ));
            }
        }
    }
    if let Some(cwd) = &args.cwd {
        if cwd.len() > MAX_CWD_BYTES {
            return Err(format!("cwd: exceeds {MAX_CWD_BYTES} bytes"));
        }
    }
    Ok(())
}

#[tauri::command(async)]
pub fn pty_spawn(
    app: AppHandle,
    manager: State<'_, PtyManager>,
    config_state: State<'_, crate::config::ConfigState>,
    args: SpawnArgs,
) -> Result<String, String> {
    validate_spawn_args(&args)?;
    let cfg = config_state.snapshot();
    let shell_str = args
        .shell
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| cfg.shell.trim());
    if shell_str.is_empty() {
        return Err("shell is empty".to_string());
    }
    let shell_path = resolve_shell(shell_str)?;
    let user_args: &[String] = args.shell_args.as_deref().unwrap_or(&cfg.shell_args);

    let id = session_id(args.id)?;
    reserve_session(&manager.sessions, &id)?;

    // Detect a stale-cwd silently-ignored case so the frontend can surface
    // it; the actual spawn still succeeds with the home-dir fallback.
    let cwd_warning = match args.cwd.as_deref() {
        Some(p) if !std::path::Path::new(p).is_dir() => {
            Some(format!("cwd {p:?} is not a directory; using home"))
        }
        _ => None,
    };

    let pty_system = native_pty_system();
    let pair = match pty_system.openpty(pty_size(args.cols, args.rows)) {
        Ok(pair) => pair,
        Err(err) => {
            release_reservation(&manager.sessions, &id);
            return Err(format!("openpty: {err}"));
        }
    };

    let master = pair.master;
    let reader = match master.try_clone_reader() {
        Ok(reader) => reader,
        Err(err) => {
            release_reservation(&manager.sessions, &id);
            return Err(format!("clone_reader: {err}"));
        }
    };
    let writer = match master.take_writer() {
        Ok(writer) => writer,
        Err(err) => {
            release_reservation(&manager.sessions, &id);
            return Err(format!("take_writer: {err}"));
        }
    };

    let cmd = build_command(
        &shell_path,
        user_args,
        args.cwd.as_deref(),
        args.env.as_ref(),
        &id,
    );

    let child = match pair.slave.spawn_command(cmd) {
        Ok(child) => child,
        Err(err) => {
            release_reservation(&manager.sessions, &id);
            return Err(format!("spawn: {err}"));
        }
    };
    drop(pair.slave);

    #[cfg(windows)]
    let child_pid = child.process_id();
    #[cfg(windows)]
    let (job, job_attached) = match child_pid {
        Some(pid) => match windows_job::attach_pid_to_new_job(pid) {
            Ok(handle) => (handle, true),
            Err(err) => {
                eprintln!("[toorin] job-attach failed for pty {id}: {err}");
                let warning = format!("Job Object attach failed: {err} (using taskkill fallback)");
                let _ = app.emit(&format!("pty:{id}:warning"), warning);
                (windows_job::JobHandle::default(), false)
            }
        },
        None => (windows_job::JobHandle::default(), false),
    };

    let session = Arc::new(PtySession {
        master: Mutex::new(master),
        writer: Mutex::new(writer),
        child: Mutex::new(child),
        #[cfg(windows)]
        job,
        #[cfg(windows)]
        child_pid,
        #[cfg(windows)]
        job_attached,
    });

    if let Err(err) = finish_session_start(&manager.sessions, &id, Arc::clone(&session)) {
        if let Ok(mut child) = session.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
        release_reservation(&manager.sessions, &id);
        // Synthetic exit emit so the frontend's tab still tears down its
        // UI listeners — without this, the leaf entry leaks the listener
        // and `pty:{id}:data` would never resolve.
        let _ = app.emit(
            &format!("pty:{id}:exit"),
            ExitPayload {
                code: None,
                success: false,
                error: Some(err.clone()),
            },
        );
        return Err(err);
    }

    if let Some(msg) = cwd_warning {
        let _ = app.emit(&format!("pty:{id}:warning"), msg);
    }

    let app_clone = app.clone();
    let sessions = Arc::clone(&manager.sessions);
    let shutting_down = Arc::clone(&manager.shutting_down);
    let session_for_thread = Arc::clone(&session);
    let thread_id = id.clone();
    // Pre-build event names once so the reader thread allocates zero strings
    // per iteration.
    let event_data = format!("pty:{id}:data");
    let event_exit = format!("pty:{id}:exit");

    std::thread::spawn(move || {
        // RAII guard: removes the session from the map even if any of the
        // emit/wait calls panic. Without it, a panic mid-`wait_child` would
        // leave `SessionEntry::Running` (and its `JobHandle`) leaked forever,
        // eventually starving `MAX_SESSIONS`.
        let _cleanup = SessionCleanup {
            sessions: Arc::clone(&sessions),
            id: thread_id.clone(),
        };
        // The whole closure runs inside catch_unwind so a panic in any
        // emit/wait call below doesn't abort the process. Requires
        // `panic = "unwind"` in [profile.release] to actually catch.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut reader = reader;
            let mut buf = vec![0u8; READ_BUFFER_BYTES];
            let mut leftover: Vec<u8> = Vec::with_capacity(READ_BUFFER_BYTES * 2);
            let mut last_flush = Instant::now();
            // Periodic-shrink counter — Vec capacity ratchets up on big
            // bursts (extend_from_slice doubles), and shrink_to only fires
            // inside the LEFTOVER_BYTES_CAP backpressure branch. Without
            // this, an hour of mixed bursty/quiet traffic leaves the
            // Vec sitting at multi-MB capacity for the rest of the session.
            let mut flush_count: u32 = 0;

            loop {
                if shutting_down.load(Ordering::Acquire) {
                    // App is tearing down — stop touching the event manager
                    // before Tauri drops it. `emit().is_err()` would catch
                    // most teardown cases, but this is the deterministic one.
                    break;
                }
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        leftover.extend_from_slice(&buf[..n]);

                        if leftover.len() >= LEFTOVER_BYTES_CAP {
                            // Backpressure guard — frontend stalled. Prefer
                            // strict drain so a mid-stream ANSI CSI sequence
                            // doesn't get replaced by REPLACEMENT chars (which
                            // would corrupt cursor moves / colour changes).
                            // Only fall back to lossy if strict drain returns
                            // nothing (buffer is one incomplete multibyte at
                            // the start) — at that point we have to give up
                            // bytes to release memory.
                            let payload = drain_all_decodable(&mut leftover)
                                .or_else(|| force_drain_lossy(&mut leftover));
                            if let Some(payload) = payload {
                                if app_clone.emit(&event_data, payload).is_err() {
                                    break; // runtime gone — stop early
                                }
                            }
                            // Shrink to prevent the Vec's peak capacity from
                            // sticking around forever.
                            leftover.shrink_to(READ_BUFFER_BYTES * 2);
                            last_flush = Instant::now();
                            continue;
                        }

                        let time_due = last_flush.elapsed() >= EMIT_FLUSH_INTERVAL;
                        let bytes_due = leftover.len() >= EMIT_FLUSH_BYTES;
                        if bytes_due || time_due {
                            // On time-based flush, force-drain so a single
                            // pending byte (e.g. partial multibyte char) doesn't
                            // stall — under bytes-based flush we use the
                            // strict drain so we don't emit half-characters
                            // unnecessarily.
                            let payload = if bytes_due {
                                drain_all_decodable(&mut leftover)
                            } else {
                                force_drain_lossy(&mut leftover)
                            };
                            if let Some(p) = payload {
                                if app_clone.emit(&event_data, p).is_err() {
                                    break;
                                }
                            }
                            last_flush = Instant::now();
                            flush_count = flush_count.wrapping_add(1);
                            // Every ~64 flushes (≈250ms at full saturation,
                            // minutes during idle typing), trim Vec capacity
                            // if it ratcheted above the steady-state target.
                            // Cheap call — shrink_to is a no-op when cap is
                            // already at/below the requested size.
                            if flush_count % 64 == 0
                                && leftover.capacity() > READ_BUFFER_BYTES * 2
                            {
                                leftover.shrink_to(READ_BUFFER_BYTES * 2);
                            }
                        }
                    }
                    Err(_) => break,
                }
            }

            // Final drain on EOF. drain_all_decodable returns None when the
            // buffer is empty, but it ALSO returns None when the buffer holds
            // an incomplete trailing multibyte prefix (e.g. a single 0xd0
            // byte that's the leading half of a Cyrillic char) — that data
            // must still surface, so the explicit lossy emit below is not
            // dead code.
            if let Some(payload) = drain_all_decodable(&mut leftover) {
                let _ = app_clone.emit(&event_data, payload);
            }
            if !leftover.is_empty() {
                let chunk = String::from_utf8_lossy(&leftover).into_owned();
                let _ = app_clone.emit(&event_data, chunk);
            }

            let exit = wait_child(&session_for_thread);
            // Emit exit FIRST so the frontend can dispose its data handler
            // before the backend forgets the session id — avoids stray
            // "session not found" errors from a late pty_write. SessionCleanup
            // (guard above) handles the remove_session call on the way out.
            let _ = app_clone.emit(&event_exit, exit);
        }));
    });

    Ok(id)
}

#[tauri::command(async)]
pub fn pty_write(manager: State<'_, PtyManager>, id: String, data: String) -> Result<(), String> {
    if data.len() > MAX_WRITE_BYTES {
        return Err(format!(
            "write payload exceeds {MAX_WRITE_BYTES} bytes (got {})",
            data.len()
        ));
    }

    let session = get_session(&manager, &id)?;
    let mut writer = lock_mutex(&session.writer, "pty writer")?;
    match writer.write_all(data.as_bytes()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
            // Child exited but the session is still `Running` until the
            // reader thread observes EOF. Kick the child explicitly so the
            // exit emit fires immediately and the frontend's tab tears
            // down its UI instead of wedging on a dead writer.
            drop(writer);
            if let Ok(mut child) = session.child.lock() {
                let _ = child.kill();
            }
            Err("write: pty closed".to_string())
        }
        Err(e) => Err(format!("write: {e}")),
    }
}

#[tauri::command(async)]
pub fn pty_resize(
    manager: State<'_, PtyManager>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let session = get_session(&manager, &id)?;
    let master = lock_mutex(&session.master, "pty master")?;
    master
        .resize(pty_size(cols, rows))
        .map_err(|e| format!("resize: {e}"))?;
    Ok(())
}

#[tauri::command(async)]
pub fn pty_kill(manager: State<'_, PtyManager>, id: String) -> Result<(), String> {
    // Make double-kill a silent no-op rather than an error. Common case:
    // tabs.close() calls kill from the store while Terminal.svelte's
    // onDestroy also kills on unmount.
    let session = match get_session(&manager, &id) {
        Ok(s) => s,
        Err(_) => return Ok(()),
    };
    let mut child = lock_mutex(&session.child, "pty child")?;
    child.kill().map_err(|e| format!("kill: {e}"))?;
    Ok(())
}

/// Returns the subset of `requested` that resolves successfully via `which`.
/// Uses rayon to run the disk-walks in parallel — for 5+ shells this turns
/// ~50ms serial into ~10ms.
#[tauri::command(async)]
pub fn list_available_shells(requested: Vec<String>) -> Vec<ShellAvailability> {
    requested
        .into_par_iter()
        .map(|name| {
            let resolved = if name.contains(std::path::MAIN_SEPARATOR) || name.contains('/') {
                let p = std::path::PathBuf::from(&name);
                if p.is_file() {
                    Some(p.to_string_lossy().into_owned())
                } else {
                    None
                }
            } else {
                which::which(&name).ok().map(|p| p.to_string_lossy().into_owned())
            };
            ShellAvailability {
                available: resolved.is_some(),
                resolved_path: resolved,
                name,
            }
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellAvailability {
    pub name: String,
    pub available: bool,
    pub resolved_path: Option<String>,
}

#[cfg(windows)]
mod windows_job {
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, SetInformationJobObject,
        JobObjectExtendedLimitInformation, JOBOBJECT_BASIC_LIMIT_INFORMATION,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    };

    /// Owned Win32 Job handle. `Option<HANDLE>` so `Drop` is idempotent —
    /// even if some unsafe path (ManuallyDrop::drop, Box leak + reclaim)
    /// were ever to fire Drop twice, the second pass takes() `None` and
    /// skips CloseHandle. Cheap insurance against a class of UB that's
    /// hard to spot at code-review time.
    pub struct JobHandle(Option<HANDLE>);

    impl Default for JobHandle {
        fn default() -> Self {
            JobHandle(None)
        }
    }

    unsafe impl Send for JobHandle {}
    unsafe impl Sync for JobHandle {}

    impl Drop for JobHandle {
        fn drop(&mut self) {
            if let Some(handle) = self.0.take() {
                if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                    unsafe {
                        CloseHandle(handle);
                    }
                }
            }
        }
    }

    pub fn attach_pid_to_new_job(pid: u32) -> Result<JobHandle, String> {
        // CreateJobObjectW's symbol is gated behind the Win32_Security
        // feature in windows-sys 0.61 — even though we pass null
        // SECURITY_ATTRIBUTES, the feature must be enabled for linkage.
        let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if job.is_null() {
            return Err("CreateJobObjectW returned null".to_string());
        }

        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation = JOBOBJECT_BASIC_LIMIT_INFORMATION {
            // KILL_ON_JOB_CLOSE: when the JobHandle drops, the OS terminates
            // every process in the job (the shell and its grandchildren).
            // SILENT_BREAKAWAY_OK: lets the child spawn its own jobs (e.g.
            // when toorin runs inside Windows Terminal which itself nests
            // a job). Without this, AssignProcessToJobObject would return
            // ERROR_ACCESS_DENIED on a system with nested-job policy off.
            LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK,
            ..unsafe { std::mem::zeroed() }
        };
        let ok = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            unsafe { CloseHandle(job) };
            return Err("SetInformationJobObject failed".to_string());
        }

        let proc_handle =
            unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SET_QUOTA, FALSE, pid) };
        if proc_handle.is_null() {
            unsafe { CloseHandle(job) };
            return Err(format!(
                "OpenProcess({pid}) failed (likely ACCESS_DENIED — child may be elevated)"
            ));
        }

        let assigned = unsafe { AssignProcessToJobObject(job, proc_handle) };
        unsafe { CloseHandle(proc_handle) };
        if assigned == 0 {
            unsafe { CloseHandle(job) };
            return Err("AssignProcessToJobObject failed".to_string());
        }

        Ok(JobHandle(Some(job)))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        classify_shell, drain_all_decodable, force_drain_lossy, ps_arg_matches,
        take_decodable_chunk, ShellKind,
    };
    use std::path::Path;

    #[test]
    fn invalid_utf8_is_emitted_lossy_and_drained() {
        let mut pending = vec![0xff, b'a'];
        let chunk = take_decodable_chunk(&mut pending).expect("invalid bytes should emit");
        assert_eq!(chunk, String::from_utf8_lossy(&[0xff, b'a']));
        assert!(pending.is_empty());
    }

    #[test]
    fn split_utf8_sequence_waits_for_next_read() {
        let mut pending = vec![0xd0];
        assert!(take_decodable_chunk(&mut pending).is_none());

        pending.push(0x96);
        let chunk = take_decodable_chunk(&mut pending).expect("complete character should emit");
        assert_eq!(
            chunk,
            String::from_utf8(vec![0xd0, 0x96]).expect("valid utf8")
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn valid_utf8_is_zero_copy_decoded() {
        let s = "привет, мир! 🦀".to_string();
        let mut pending = s.clone().into_bytes();
        let chunk = take_decodable_chunk(&mut pending).expect("valid utf8 should emit");
        assert_eq!(chunk, s);
    }

    #[test]
    fn invalid_mid_buffer_preserves_valid_tail() {
        let mut pending = vec![b'A', b'B', 0xff, 0xfe, b'C', b'D'];
        let first = take_decodable_chunk(&mut pending).expect("should emit valid+invalid run");
        assert!(first.starts_with("AB"));
        assert!(first.contains('\u{FFFD}'));
        assert_eq!(pending, vec![b'C', b'D']);

        let rest = take_decodable_chunk(&mut pending).expect("tail should emit");
        assert_eq!(rest, "CD");
        assert!(pending.is_empty());
    }

    #[test]
    fn drain_all_decodable_concatenates_chunks() {
        let mut pending = vec![b'A', 0xff, b'B'];
        let payload = drain_all_decodable(&mut pending).expect("emits something");
        assert!(payload.starts_with('A'));
        assert!(payload.ends_with('B'));
        assert!(payload.contains('\u{FFFD}'));
        assert!(pending.is_empty());
    }

    #[test]
    fn force_drain_lossy_emits_partial_prefix() {
        // Single Russian leading byte — incomplete UTF-8.
        let mut pending = vec![0xd0];
        // Strict drain returns None.
        assert!(take_decodable_chunk(&mut pending.clone()).is_none());
        // Force-drain emits lossy and clears the buffer.
        let payload = force_drain_lossy(&mut pending).expect("force drain emits");
        assert!(payload.contains('\u{FFFD}'));
        assert!(pending.is_empty());
    }

    #[test]
    fn powershell_arg_prefix_detection() {
        assert!(ps_arg_matches("-Command", "Command"));
        assert!(ps_arg_matches("-command", "Command"));
        assert!(ps_arg_matches("-c", "Command"));
        assert!(ps_arg_matches("-com", "Command"));
        assert!(ps_arg_matches("--Command", "Command"));
        assert!(ps_arg_matches("-Command:script", "Command"));
        assert!(ps_arg_matches("-NoE", "NoExit"));
        assert!(!ps_arg_matches("-NoLogo", "NoExit"));
        assert!(!ps_arg_matches("-CommandWithExtra", "Command"));
        assert!(!ps_arg_matches("", "Command"));
    }

    #[test]
    fn classify_pwsh_variants() {
        assert!(matches!(
            classify_shell(Path::new("pwsh.exe")),
            ShellKind::PowerShell
        ));
        assert!(matches!(
            classify_shell(Path::new("pwsh-preview.exe")),
            ShellKind::PowerShell
        ));
        assert!(matches!(
            classify_shell(Path::new("pwsh-7.4.exe")),
            ShellKind::PowerShell
        ));
        assert!(matches!(
            classify_shell(Path::new("powershell.exe")),
            ShellKind::PowerShell
        ));
        assert!(matches!(
            classify_shell(Path::new("powershell_ise.exe")),
            ShellKind::PowerShell
        ));
        assert!(matches!(classify_shell(Path::new("cmd.exe")), ShellKind::Cmd));
        assert!(matches!(classify_shell(Path::new("wsl.exe")), ShellKind::Wsl));
        assert!(matches!(
            classify_shell(Path::new("bash.exe")),
            ShellKind::Other
        ));
    }
}
