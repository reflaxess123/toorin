#[cfg(not(target_os = "windows"))]
use std::process::Command;

#[tauri::command(async)]
pub fn open_url(url: String) -> Result<(), String> {
    let url = validated_url(&url)?;
    open_target(url)
}

#[tauri::command(async)]
pub fn open_config_file(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::config::ConfigState>,
) -> Result<(), String> {
    let path = state.resolved_path(&app)?;
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
        }
        std::fs::write(&path, crate::config::SAMPLE_CONFIG)
            .map_err(|e| format!("write default config: {e}"))?;
    }
    open_target(&path.to_string_lossy())
}

fn validated_url(url: &str) -> Result<&str, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("url is empty".to_string());
    }

    let Some((scheme, _)) = url.split_once(':') else {
        return Err("url is missing a scheme".to_string());
    };

    if !scheme
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
    {
        return Err("url scheme contains unsupported characters".to_string());
    }

    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" | "mailto" => Ok(url),
        _ => Err(format!("unsupported url scheme: {scheme}")),
    }
}

#[cfg(target_os = "windows")]
fn open_target(target: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    fn to_wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    // ShellExecuteW invokes URL/file association handlers via COM. Without
    // a thread-local STA apartment some AV shell extensions (Kaspersky,
    // Sophos) refuse to load and the click silently fails. We init STA
    // for this call only; CoInitializeEx returns S_FALSE if already
    // initialised on this thread — still safe to call CoUninitialize at end.
    // COINIT_APARTMENTTHREADED is `i32` in windows-sys but the function
    // expects `u32` since 0.61 — bitwise reinterpretation is what every
    // sample does and matches the underlying Win32 ABI.
    let hr = unsafe { CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    // S_OK = 0, S_FALSE = 1 — both fine. Negative HRESULT is failure.
    let initialized_here = hr >= 0;

    let verb = to_wide("open");
    let file = to_wide(target);
    const SW_SHOWNORMAL: i32 = 1;

    let hinst = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };

    if initialized_here {
        // Always pair Init/Uninit even if Init returned S_FALSE — Win docs
        // require the reference count to balance.
        unsafe { CoUninitialize() };
    }

    // ShellExecuteW returns an HINSTANCE that's actually an error code when
    // ≤ 32. 1155 (ERROR_NO_ASSOCIATION) also turns up for non-`open` verb
    // mismatches on certain shell-extension installs.
    let code = hinst as isize;
    if code <= 32 || code == 1155 {
        // For a `.toml` (or any path) without an associated handler, fall
        // back to notepad so the user can at least see and edit. Don't do
        // this for URLs — opening `https://...` in notepad makes no sense.
        let is_url = target.starts_with("http://")
            || target.starts_with("https://")
            || target.starts_with("mailto:");
        // Broadened from {31, 32, 1155} to any code in the HINSTANCE error
        // range (≤32). Codes 2 (ERROR_FILE_NOT_FOUND) and 5
        // (ERROR_ACCESS_DENIED) also turn up when the user opens a path
        // with no associated handler — notepad is still the safe choice.
        if !is_url && code <= 32 {
            std::process::Command::new("notepad.exe")
                .arg(target)
                .spawn()
                .map_err(|e| format!("open (notepad fallback): {e}"))?;
            return Ok(());
        }
        return Err(format!("ShellExecuteW failed (code {code}) for {target:?}"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn open_target(target: &str) -> Result<(), String> {
    Command::new("open")
        .arg(target)
        .spawn()
        .map_err(|e| format!("open: {e}"))?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn open_target(target: &str) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(target)
        .spawn()
        .map_err(|e| format!("open: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validated_url;

    #[test]
    fn allows_expected_url_schemes() {
        assert!(validated_url("https://example.com/?a=1&b=2").is_ok());
        assert!(validated_url("http://example.com").is_ok());
        assert!(validated_url("mailto:test@example.com").is_ok());
    }

    #[test]
    fn rejects_non_url_and_unexpected_schemes() {
        assert!(validated_url(r"C:\Temp\config.toml").is_err());
        assert!(validated_url("file:///C:/Temp/config.toml").is_err());
        assert!(validated_url("javascript:alert(1)").is_err());
        assert!(validated_url("powershell://anything").is_err());
    }
}
