//! Melue's log: the kit's (kael_kit::log): everything it prints (the sync, the car, playback, start-up, and Rust
//! panics) also goes to a small rolling file (1 MB, then `melue.log.1`), which can be read days later.
//!
//! Android: `Android/data/<the app's package>/files/melue.log` (over adb, or shared from About), and Android's own log
//! (tag "Melue", which only keeps a few hours). Windows: `%LOCALAPPDATA%\<the app's identity>\logs\melue.log` (About
//! opens its folder), and the console still shows it (`tauri dev`). The official app is com.simon.melue; a development
//! or test build com.simon.melue.dev ("Melue Dev": its own data, tauri.dev.conf.json).

use kael_kit::log::file;
#[cfg(not(target_os = "android"))]
use kael_kit::log::dir;

/// Starts sending printed output to the log file (and Android's log). Once, first thing (more calls do nothing).
pub fn start() {
    kael_kit::log::start(crate::IDENTITY, "melue", concat!("Melue ", env!("CARGO_PKG_VERSION")));
}

/// About's log row: the phone hands the log to Android's share sheet; the computer shows it in its folder.
#[tauri::command]
pub fn log_show(app: tauri::AppHandle) -> Result<(), String> {
    let file = file().ok_or("Melue keeps no log here")?;
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_melue_android::MelueAndroidExt;
        return app.melue_android().share_file(&file.to_string_lossy(), "Melue's log");
    }
    #[cfg(not(target_os = "android"))]
    {
        use tauri_plugin_opener::OpenerExt;
        if !file.exists() {
            return app.opener().open_path(dir().unwrap().to_string_lossy(), None::<&str>).map_err(|e| e.to_string());
        }
        app.opener().reveal_item_in_dir(&file).map_err(|e| e.to_string())
    }
}
