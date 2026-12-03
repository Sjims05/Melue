//! Where the share's password (and the GitHub token) is kept, never in the library's database: the kit's
//! (kael_kit::secrets: the system's secure store, a plain file, or memory, as the person picks in
//! [`PasswordStore`]), with Melue's own [`SystemSecrets`]: the system's store under Melue's name on a computer
//! ("Melue Dev" for a development build, so it never reads or changes the official app's), and on Android the
//! Android Keystore (Melue's Android plugin: encrypted with a key that never leaves the phone's secure hardware).

pub use kael_kit::secrets::{FileSecrets, MemorySecrets, PasswordStore, Secrets};
use tauri::AppHandle;

/// The name Melue's secrets are kept under in the system's store (a computer).
#[cfg(not(target_os = "android"))]
pub(crate) const SERVICE: &str = if cfg!(debug_assertions) { "Melue Dev" } else { "Melue" };

/// The system's secure store: the computer's (the kit's), or the Android Keystore.
pub struct SystemSecrets {
    #[cfg(target_os = "android")]
    app: AppHandle,
    #[cfg(not(target_os = "android"))]
    store: kael_kit::secrets::SystemSecrets,
}

impl SystemSecrets {
    pub fn new(app: &AppHandle) -> Self {
        #[cfg(target_os = "android")]
        return Self { app: app.clone() };
        #[cfg(not(target_os = "android"))]
        {
            let _ = app;
            Self { store: kael_kit::secrets::SystemSecrets::new(SERVICE) }
        }
    }
}

impl Secrets for SystemSecrets {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "android")]
        {
            use tauri_plugin_melue_android::MelueAndroidExt;
            self.app.melue_android().secret_get(key)
        }
        #[cfg(not(target_os = "android"))]
        self.store.get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            use tauri_plugin_melue_android::MelueAndroidExt;
            self.app.melue_android().secret_set(key, value)
        }
        #[cfg(not(target_os = "android"))]
        self.store.set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            use tauri_plugin_melue_android::MelueAndroidExt;
            self.app.melue_android().secret_delete(key)
        }
        #[cfg(not(target_os = "android"))]
        self.store.delete(key)
    }
}
