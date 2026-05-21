mod config;
mod external;
mod pty;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(pty::PtyManager::default())
        .manage(config::ConfigState::default())
        .invoke_handler(tauri::generate_handler![
            pty::pty_spawn,
            pty::pty_write,
            pty::pty_resize,
            pty::pty_kill,
            pty::list_available_shells,
            config::get_config,
            config::reload_config,
            config::config_file_path,
            config::config_last_error,
            config::write_config,
            external::open_url,
            external::open_config_file,
        ])
        .setup(|app| {
            // Load config off the main thread so the first paint doesn't
            // block on disk IO. Wrapped in catch_unwind so a TOML parser
            // panic doesn't kill the whole app.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    use tauri::Emitter;
                    let outcome = config::load_or_create(&handle);
                    handle
                        .state::<config::ConfigState>()
                        .write(outcome.config.clone());
                    handle
                        .state::<config::ConfigState>()
                        .set_last_error(outcome.parse_error.clone());
                    let _ = handle.emit("config-updated", outcome.config);
                    if let Some(err) = outcome.parse_error {
                        let _ = handle.emit("config-error", err);
                    }
                }));
                if result.is_err() {
                    eprintln!("[toorin] config-load thread panicked; using built-in defaults");
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // When the main window is closing, terminate all PTY children
            // (and their grandchildren via Job Objects on Windows) before
            // Tauri tears the runtime down.
            if matches!(event, tauri::WindowEvent::CloseRequested { .. })
                && window.label() == "main"
            {
                if let Some(manager) = window.app_handle().try_state::<pty::PtyManager>() {
                    manager.kill_all();
                }
            }
        })
        .run(tauri::generate_context!());

    if let Err(e) = result {
        eprintln!("[toorin] fatal: tauri runtime exited with error: {e}");
        std::process::exit(1);
    }
}
