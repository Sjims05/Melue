//! Updating Melue on a phone (computers use Tauri's updater; both: src/lib/updates.ts, the kit's `fromApk` here): the
//! newest published release and its APK (the kit's `GitHub::latest_apk`), downloaded into the app's cache and handed
//! to Android's installer (the kit's Android plugin), which installs it only when it's signed like the installed app.

use tauri::{AppHandle, Emitter, Manager};

/// The download's progress, for the app: `{ done, total }` (bytes).
pub const PROGRESS_EVENT: &str = "update-download";

fn apk_file(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app.path().app_cache_dir().map_err(|e| e.to_string())?.join("update").join("melue-update.apk"))
}

/// The newest published release and its APK (None: none published yet, or none with an APK).
#[tauri::command(async)]
pub fn update_latest_release() -> Result<Option<kael_kit::github::ApkRelease>, String> {
    crate::github::github().latest_apk()
}

/// Downloads the APK at `url` into the app's cache (its progress as `update-download` events).
#[tauri::command(async)]
pub fn update_download_apk(app: AppHandle, url: String, size: u64) -> Result<(), String> {
    crate::github::github().download(&url, size, &apk_file(&app)?, |done, total| {
        let _ = app.emit(PROGRESS_EVENT, serde_json::json!({ "done": done, "total": total }));
    })
}

/// Hands the downloaded APK to Android's installer. Err("allow"): the user has to allow Melue to install apps first
/// (Android's screen for it is open); then this again.
#[tauri::command(async)]
pub fn update_install_downloaded(app: AppHandle) -> Result<(), String> {
    let file = apk_file(&app)?;
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_kael::KaelExt;
        app.kael().install_apk(&file.to_string_lossy())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = file;
        Err("installing an APK is for phones".into())
    }
}
