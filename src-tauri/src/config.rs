use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Duration;
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Config {
    pub font_family: String,
    pub font_size: u16,
    pub line_height: f32,
    pub cursor_style: String,
    pub cursor_blink: bool,
    pub scrollback: u32,
    pub shell: String,
    pub shell_args: Vec<String>,
    pub theme: String,
    pub background: Option<String>,
    pub foreground: Option<String>,
    pub cursor_color: Option<String>,
    pub accent: Option<String>,
    pub padding_x: u16,
    pub padding_y: u16,
    #[serde(default = "default_keybinds")]
    pub keybinds: HashMap<String, String>,
    /// User-defined profiles loaded from `[[profiles]]` TOML tables.
    /// The Rust side only round-trips this — the frontend merges these
    /// with the hardcoded shell catalogue and exposes them in the palette's
    /// `New Tab — …` expand list.
    #[serde(default)]
    pub profiles: Vec<ProfileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ProfileEntry {
    pub id: String,
    pub label: Option<String>,
    pub shell: String,
    pub shell_args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Option<HashMap<String, String>>,
    pub icon: Option<String>,
}

impl Default for ProfileEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: None,
            shell: String::new(),
            shell_args: Vec::new(),
            cwd: None,
            env: None,
            icon: None,
        }
    }
}

fn default_keybinds() -> HashMap<String, String> {
    (*DEFAULT_KEYBINDS).clone()
}

/// Module-level cache for default keybinds — avoids rebuilding the HashMap on
/// every Config::default() / normalize() call.
static DEFAULT_KEYBINDS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut m: HashMap<String, String> = HashMap::new();
    m.insert("ctrl+shift+t".into(), "new_tab".into());
    m.insert("ctrl+shift+w".into(), "close_pane".into());
    m.insert("ctrl+w".into(), "close_pane".into());
    m.insert("ctrl+shift+d".into(), "split_h".into());
    m.insert("ctrl+shift+e".into(), "split_v".into());
    m.insert("ctrl+shift+p".into(), "palette_open".into());
    m.insert("ctrl+f".into(), "search".into());
    m.insert("ctrl+,".into(), "open_config".into());
    m.insert("ctrl+shift+r".into(), "reload_config".into());
    m.insert("ctrl+shift+l".into(), "toggle_theme".into());
    m.insert("ctrl+tab".into(), "next_tab".into());
    m.insert("ctrl+shift+tab".into(), "prev_tab".into());
    for i in 1..=9 {
        m.insert(format!("alt+{i}"), format!("switch_tab:{}", i - 1));
    }
    m
});

impl Default for Config {
    fn default() -> Self {
        Self {
            font_family: "JetBrainsMono NFM".into(),
            font_size: 16,
            line_height: 1.2,
            cursor_style: "bar".into(),
            cursor_blink: true,
            scrollback: 10_000,
            shell: "pwsh.exe".into(),
            shell_args: vec!["-NoLogo".into()],
            theme: "dark".into(),
            background: None,
            foreground: None,
            cursor_color: None,
            accent: None,
            padding_x: 12,
            padding_y: 8,
            keybinds: DEFAULT_KEYBINDS.clone(),
            profiles: Vec::new(),
        }
    }
}

impl Config {
    fn normalize(mut self) -> Self {
        if self.font_family.trim().is_empty() {
            self.font_family = "JetBrainsMono NFM".into();
        }
        self.font_size = self.font_size.clamp(8, 72);
        if !self.line_height.is_finite() {
            self.line_height = 1.2;
        } else {
            self.line_height = self.line_height.clamp(1.0, 2.5);
        }
        if !matches!(self.cursor_style.as_str(), "bar" | "block" | "underline") {
            self.cursor_style = "bar".into();
        }
        self.scrollback = self.scrollback.clamp(100, 1_000_000);
        if self.shell.trim().is_empty() {
            self.shell = "pwsh.exe".into();
        }
        // Theme: previously whitelisted to dark|light. Now: any non-empty
        // string passes — frontend's themes registry decides what's known
        // and falls back gracefully. This lets user-defined themes from TOML
        // round-trip through Rust without being clobbered.
        if self.theme.trim().is_empty() {
            self.theme = "dark".into();
        }
        self.background = normalize_hex_color(self.background);
        self.foreground = normalize_hex_color(self.foreground);
        self.cursor_color = normalize_hex_color(self.cursor_color);
        self.accent = normalize_hex_color(self.accent);
        self.padding_x = self.padding_x.min(128);
        self.padding_y = self.padding_y.min(128);

        // Merge defaults for missing keys. We can't gate on `len < default`
        // because the user might have replaced one default with a custom
        // binding (len equal, but a default key is missing). Use a key-set
        // check instead, then merge entry-by-entry without touching keys
        // the user already overrode.
        if !DEFAULT_KEYBINDS.keys().all(|k| self.keybinds.contains_key(k)) {
            for (key, action) in DEFAULT_KEYBINDS.iter() {
                self.keybinds
                    .entry(key.clone())
                    .or_insert_with(|| action.clone());
            }
        }

        self
    }
}

fn normalize_hex_color(color: Option<String>) -> Option<String> {
    let color = color?;
    let trimmed = color.trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

pub const SAMPLE_CONFIG: &str = r##"# toorin config — Ghostty-style flat TOML
# location: %APPDATA%\com.toorin.app\config.toml on Windows
# edit in any external editor; reload via the command palette (Ctrl+Shift+P → Reload Config from Disk)

# ───── typography
font-family = "JetBrainsMono NFM"
font-size = 16
line-height = 1.2

# ───── cursor
cursor-style = "bar"     # bar | block | underline
cursor-blink = true

# ───── scrollback buffer
scrollback = 10000

# ───── default shell used for new tabs
# Common values:
#   shell = "pwsh.exe"        (PowerShell 7+, recommended — Starship / Oh-My-Posh live here)
#   shell = "powershell.exe"  (Windows PowerShell 5.1)
#   shell = "cmd.exe"
#   shell = "wsl.exe"
shell = "pwsh.exe"
shell-args = ["-NoLogo"]

# ───── theme & colors
# Built-in: "dark" | "light". User themes can be added later.
# Override any field with explicit hexes below.
theme = "dark"
# background = "#0e0e11"
# foreground = "#fafafa"
# cursor-color = "#d9ff42"
# accent = "#d9ff42"

# ───── viewport padding (px)
padding-x = 12
padding-y = 8

# ───── custom profiles — add as many [[profiles]] tables as you want.
# Each one shows up in the command palette under "New Tab — <label>" and
# can be bound to a hotkey via `new_tab:<id>` in [keybinds] below.
#
# [[profiles]]
# id = "wsl-ubuntu"
# label = "WSL · Ubuntu"
# shell = "wsl.exe"
# shell-args = ["-d", "Ubuntu"]
# cwd = "C:\\code"
# env = { STARSHIP_CONFIG = "C:\\Users\\me\\.starship-ubuntu.toml" }
#
# [[profiles]]
# id = "ssh-prod"
# label = "SSH · prod"
# shell = "ssh.exe"
# shell-args = ["prod.example.com"]

# ───── keybindings — Windows Terminal style
[keybinds]
"ctrl+shift+t" = "new_tab"
"ctrl+shift+w" = "close_pane"        # closes the focused pane; last pane = closes tab
"ctrl+w" = "close_pane"              # alias matching VS Code / Windows Terminal muscle memory
"ctrl+shift+d" = "split_h"           # split horizontally (new pane to the right)
"ctrl+shift+e" = "split_v"           # split vertically (new pane below)
"ctrl+shift+p" = "palette_open"      # command palette
"ctrl+f" = "search"                  # find in scrollback (Esc to close)
"ctrl+," = "open_config"             # open config.toml in your external editor
"ctrl+shift+r" = "reload_config"     # re-read config.toml without restarting
"ctrl+shift+l" = "toggle_theme"      # flip between dark and light
"ctrl+tab" = "next_tab"
"ctrl+shift+tab" = "prev_tab"
"alt+1" = "switch_tab:0"
"alt+2" = "switch_tab:1"
"alt+3" = "switch_tab:2"
"alt+4" = "switch_tab:3"
"alt+5" = "switch_tab:4"
"alt+6" = "switch_tab:5"
"alt+7" = "switch_tab:6"
"alt+8" = "switch_tab:7"
"alt+9" = "switch_tab:8"
"##;

pub fn config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("app_config_dir: {e}"))?;
    Ok(dir.join("config.toml"))
}

/// Outcome of a load attempt. The frontend surfaces `parse_error` as a toast
/// banner so the user knows their config was ignored due to a typo.
pub struct LoadOutcome {
    pub config: Config,
    pub parse_error: Option<String>,
}

pub fn load_or_create(app: &tauri::AppHandle) -> LoadOutcome {
    let path = match config_path(app) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("[toorin] config path error: {err}");
            return LoadOutcome {
                config: Config::default(),
                parse_error: Some(err),
            };
        }
    };
    if let Some(parent) = path.parent() {
        if let Err(err) = std::fs::create_dir_all(parent) {
            eprintln!("[toorin] create config dir failed: {err}");
            return LoadOutcome {
                config: Config::default(),
                parse_error: Some(format!("create config dir: {err}")),
            };
        }
    }
    if !path.exists() {
        if let Err(err) = std::fs::write(&path, SAMPLE_CONFIG) {
            eprintln!("[toorin] write default config failed: {err}");
        }
        return LoadOutcome {
            config: Config::default(),
            parse_error: None,
        };
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => match toml::from_str::<Config>(&text) {
            Ok(cfg) => LoadOutcome {
                config: cfg.normalize(),
                parse_error: None,
            },
            Err(err) => {
                eprintln!("[toorin] config parse error: {err}, using defaults");
                LoadOutcome {
                    config: Config::default(),
                    parse_error: Some(format!("config.toml parse error: {err}")),
                }
            }
        },
        Err(err) => {
            eprintln!("[toorin] read config failed: {err}");
            LoadOutcome {
                config: Config::default(),
                parse_error: Some(format!("read config failed: {err}")),
            }
        }
    }
}

/// Writes config atomically: serialize → write to `<path>.tmp` → rename.
/// On Windows, NTFS rename within the same volume is atomic. This prevents a
/// half-written `config.toml` on crash / disk-full mid-write.
fn write_config_atomic(path: &std::path::Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
    }
    let tmp = path.with_extension("toml.tmp");
    // toml::to_string_pretty emits LF-only line endings. On Windows the
    // notepad fallback (and legacy editors) collapse LF-only files to a
    // single line, making the config unreadable for the very users we open
    // notepad for. Single replace is enough — toml::to_string_pretty
    // guarantees zero CRLF in its output, so no defensive "first to LF"
    // pass needed (a double-replace would also miss bare CR cases, which
    // this serializer never emits anyway).
    #[cfg(windows)]
    let contents = contents.replace('\n', "\r\n");
    #[cfg(windows)]
    let contents: &str = &contents;
    if let Err(err) = std::fs::write(&tmp, contents) {
        return Err(format!("write tmp: {err}"));
    }
    // Defender realtime scan briefly opens the target file → rename fails
    // with ACCESS_DENIED (os error 5). Short retry with jittered backoff
    // catches >99% of these without leaving stale `.tmp` litter.
    let mut last_err: Option<std::io::Error> = None;
    for delay_ms in [0u64, 30, 90] {
        if delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => last_err = Some(e),
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(format!(
        "rename: {}",
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "unknown".into())
    ))
}

/// State holder for the live Config. Uses ArcSwap for lock-free reads — every
/// `pty_spawn` calls snapshot() to look up the shell, and the previous
/// `Mutex<Arc<Config>>` serialized these across all tabs.
pub struct ConfigState {
    inner: ArcSwap<Config>,
    last_error: ArcSwap<Option<String>>,
    /// Cached resolved config path. `app.path().app_config_dir()` hits
    /// `SHGetKnownFolderPath` on Windows on every call — this is set once
    /// and reused by every subsequent get/write/reload/open.
    cached_path: OnceLock<PathBuf>,
}

impl Default for ConfigState {
    fn default() -> Self {
        Self {
            inner: ArcSwap::from_pointee(Config::default()),
            last_error: ArcSwap::from_pointee(None),
            cached_path: OnceLock::new(),
        }
    }
}

impl ConfigState {
    /// Returns a cheap pointer clone of the live config (no lock).
    pub fn snapshot(&self) -> Arc<Config> {
        self.inner.load_full()
    }

    pub fn write(&self, cfg: Config) {
        self.inner.store(Arc::new(cfg.normalize()));
    }

    pub fn set_last_error(&self, err: Option<String>) {
        self.last_error.store(Arc::new(err));
    }

    pub fn last_error(&self) -> Option<String> {
        (**self.last_error.load()).clone()
    }

    /// Memoised `config_path` — same Result every call after the first.
    pub fn resolved_path(&self, app: &tauri::AppHandle) -> Result<PathBuf, String> {
        if let Some(p) = self.cached_path.get() {
            return Ok(p.clone());
        }
        let p = config_path(app)?;
        let _ = self.cached_path.set(p.clone());
        Ok(p)
    }
}

#[tauri::command]
pub fn get_config(state: tauri::State<'_, ConfigState>) -> Config {
    (*state.snapshot()).clone()
}

#[tauri::command]
pub fn config_last_error(state: tauri::State<'_, ConfigState>) -> Option<String> {
    state.last_error()
}

#[tauri::command(async)]
pub fn reload_config(app: tauri::AppHandle, state: tauri::State<'_, ConfigState>) -> Config {
    use tauri::Emitter;
    let outcome = load_or_create(&app);
    state.write(outcome.config.clone());
    state.set_last_error(outcome.parse_error.clone());
    // Always emit config-error so frontend can clear its toast — None when
    // clean, Some(msg) when broken.
    let _ = app.emit("config-error", outcome.parse_error);
    outcome.config
}

#[tauri::command]
pub fn config_file_path(
    app: tauri::AppHandle,
    state: tauri::State<'_, ConfigState>,
) -> Result<String, String> {
    state
        .resolved_path(&app)
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn write_config(
    app: tauri::AppHandle,
    state: tauri::State<'_, ConfigState>,
    cfg: Config,
) -> Result<(), String> {
    use tauri::Emitter;
    let cfg = cfg.normalize();
    let toml_str = toml::to_string_pretty(&cfg).map_err(|e| format!("serialize: {e}"))?;
    let path = state.resolved_path(&app)?;
    write_config_atomic(&path, &toml_str)?;
    // Order: state.write → set_last_error(None) → emit config-error(None)
    // → emit config-updated. By clearing the error event BEFORE the
    // config-updated event, the frontend's listeners see a consistent
    // "clean" state when it processes the new config.
    state.write(cfg.clone());
    state.set_last_error(None);
    let _ = app.emit("config-error", Option::<String>::None);
    let _ = app.emit("config-updated", cfg);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Config;
    use std::collections::HashMap;

    #[test]
    fn normalize_repairs_unsafe_values_and_merges_keybinds() {
        let cfg = Config {
            font_family: " ".into(),
            font_size: 1,
            line_height: f32::NAN,
            cursor_style: "wide".into(),
            cursor_blink: true,
            scrollback: 0,
            shell: " ".into(),
            shell_args: vec!["-NoLogo".into()],
            theme: " ".into(),
            background: Some("red".into()),
            foreground: Some("#aabbcc".into()),
            cursor_color: Some("#xyzxyz".into()),
            accent: Some("#D9FF42".into()),
            padding_x: u16::MAX,
            padding_y: u16::MAX,
            keybinds: HashMap::new(),
            profiles: Vec::new(),
        }
        .normalize();

        assert_eq!(cfg.font_family, Config::default().font_family);
        assert_eq!(cfg.font_size, 8);
        assert_eq!(cfg.line_height, Config::default().line_height);
        assert_eq!(cfg.cursor_style, "bar");
        assert_eq!(cfg.scrollback, 100);
        assert_eq!(cfg.shell, "pwsh.exe");
        assert_eq!(cfg.theme, "dark");
        assert_eq!(cfg.background, None);
        assert_eq!(cfg.foreground, Some("#aabbcc".into()));
        assert_eq!(cfg.cursor_color, None);
        assert_eq!(cfg.accent, Some("#D9FF42".into()));
        assert_eq!(cfg.padding_x, 128);
        assert_eq!(cfg.padding_y, 128);
        assert_eq!(
            cfg.keybinds.get("ctrl+shift+w").map(String::as_str),
            Some("close_pane")
        );
    }

    #[test]
    fn normalize_preserves_unknown_theme_string() {
        let cfg = Config {
            theme: "tokyonight".into(),
            ..Config::default()
        }
        .normalize();
        // Frontend's themes registry now decides what's valid; Rust just
        // round-trips any non-empty string.
        assert_eq!(cfg.theme, "tokyonight");
    }
}
