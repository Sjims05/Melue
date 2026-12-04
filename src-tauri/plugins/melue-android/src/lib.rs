//! Melue's own Android code (see android/): the permissions to read the music (and, opt-in, photos) on the phone,
//! Android's music index, moving and trashing music, the phone's media volume, and the car with Melue closed
//! (CarQueue.kt). The general Android parts (updating, secrets, the bars, screenshots, sharing, the sync notification,
//! the app's events) are the kit's (tauri-plugin-kael). Melue's Rust code uses it through [`MelueAndroidExt`]; there
//! are no JavaScript commands. Elsewhere than Android the plugin does nothing.

use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Runtime;

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("melue-android")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle = _api.register_android_plugin("com.simon.melue.android", "MelueAndroidPlugin")?;
                _app.manage(android::MelueAndroid(handle));
            }
            Ok(())
        })
        .build()
}

/// Whether Melue may read the music on the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionState {
    Granted,
    Denied,
    /// Not asked yet: requesting shows Android's dialog.
    Prompt,
    /// Denied once: requesting shows the dialog again (explain why first).
    PromptWithRationale,
}

/// A song (or playlist file) in Android's index.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicFile {
    /// The file's path (readable with the music permission).
    pub path: String,
    pub name: String,
    pub size: i64,
    /// Milliseconds since 1970.
    pub modified_at: i64,
}

#[cfg(target_os = "android")]
pub use android::{MelueAndroid, MelueAndroidExt};

#[cfg(target_os = "android")]
mod android {
    use serde::{Deserialize, Serialize};
    use tauri::ipc::Channel;
    use tauri::plugin::PluginHandle;
    use tauri::{Manager, Runtime};

    use super::{MusicFile, PermissionState};

    pub struct MelueAndroid<R: Runtime>(pub(crate) PluginHandle<R>);

    #[derive(Deserialize)]
    struct State {
        state: PermissionState,
    }

    #[derive(Deserialize)]
    struct Count {
        count: u64,
    }

    #[derive(Deserialize)]
    struct Files {
        files: Vec<MusicFile>,
    }

    #[derive(Serialize)]
    struct Move<'a> {
        document: &'a str,
        from: &'a str,
        to: &'a str,
    }

    #[derive(Deserialize)]
    struct Moved {
        uri: String,
    }

    #[derive(Serialize)]
    struct Paths<'a> {
        paths: &'a [String],
    }

    #[derive(Deserialize)]
    struct Found {
        found: u32,
    }

    #[derive(Deserialize)]
    struct MediaVolume {
        step: u32,
        max: u32,
    }

    #[derive(Serialize)]
    struct Step {
        step: u32,
    }

    #[derive(Serialize)]
    struct Listen {
        event: String,
        handler: Channel<serde_json::Value>,
    }

    impl<R: Runtime> MelueAndroid<R> {
        pub fn music_permission(&self) -> Result<PermissionState, String> {
            self.0.run_mobile_plugin::<State>("musicPermission", ()).map(|s| s.state).map_err(|e| e.to_string())
        }

        /// Asks for the permission when it isn't granted (waits for the user's answer).
        pub fn request_music_permission(&self) -> Result<PermissionState, String> {
            self.0.run_mobile_plugin::<State>("requestMusicPermission", ()).map(|s| s.state).map_err(|e| e.to_string())
        }

        /// Whether Melue may read the photos on the phone (cover images next to the songs).
        pub fn photos_permission(&self) -> Result<PermissionState, String> {
            self.0.run_mobile_plugin::<State>("photosPermission", ()).map(|s| s.state).map_err(|e| e.to_string())
        }

        /// Asks for the photos permission when it isn't granted (waits for the user's answer).
        pub fn request_photos_permission(&self) -> Result<PermissionState, String> {
            self.0.run_mobile_plugin::<State>("requestPhotosPermission", ()).map(|s| s.state).map_err(|e| e.to_string())
        }

        /// How many songs Android's music index has.
        pub fn count_music(&self) -> Result<u64, String> {
            self.0.run_mobile_plugin::<Count>("countMusic", ()).map(|c| c.count).map_err(|e| e.to_string())
        }

        /// Every song in Android's music index.
        pub fn list_music(&self) -> Result<Vec<MusicFile>, String> {
            self.0.run_mobile_plugin::<Files>("listMusic", ()).map(|f| f.files).map_err(|e| e.to_string())
        }

        /// The playlist files (.m3u, .m3u8) in Android's index (possibly none with only the music permission).
        pub fn list_playlists(&self) -> Result<Vec<MusicFile>, String> {
            self.0.run_mobile_plugin::<Files>("listPlaylists", ()).map(|f| f.files).map_err(|e| e.to_string())
        }

        /// Moves a document of a chosen folder (`document`, in folder `from`) into folder `to` of it, keeping the
        /// file and its time. Returns its new address.
        pub fn move_document(&self, document: &str, from: &str, to: &str) -> Result<String, String> {
            self.0
                .run_mobile_plugin::<Moved>("moveDocument", Move { document, from, to })
                .map(|m| m.uri)
                .map_err(|e| e.to_string())
        }

        /// Moves songs of the music index (by file path) to Android's trash, after Android asks the user. Returns
        /// how many were found.
        pub fn trash_music(&self, paths: &[String]) -> Result<u32, String> {
            self.0.run_mobile_plugin::<Found>("trashMusic", Paths { paths }).map(|f| f.found).map_err(|e| e.to_string())
        }

        /// Remembers the app's data folder, for the car with Melue closed (CarQueue.kt).
        pub fn remember_data_dir(&self, dir: &str) -> Result<(), String> {
            #[derive(Serialize)]
            struct Dir<'a> {
                dir: &'a str,
            }
            self.0.run_mobile_plugin::<serde_json::Value>("rememberDataDir", Dir { dir }).map(|_| ()).map_err(|e| e.to_string())
        }

        /// The phone's media volume (what its volume buttons change): the step it's at, and how many there are.
        pub fn media_volume(&self) -> Result<(u32, u32), String> {
            self.0.run_mobile_plugin::<MediaVolume>("mediaVolume", ()).map(|v| (v.step, v.max)).map_err(|e| e.to_string())
        }

        /// Sets the phone's media volume to `step` (0 to its max), without showing Android's volume panel.
        pub fn set_media_volume(&self, step: u32) -> Result<(), String> {
            self.0.run_mobile_plugin::<serde_json::Value>("setMediaVolume", Step { step }).map(|_| ()).map_err(|e| e.to_string())
        }

        /// Calls `handler` for each of the plugin's `event`s ("musicChanged"; the app's own: the kit's plugin).
        pub fn listen(&self, event: &str, handler: impl Fn() + Send + Sync + 'static) -> Result<(), String> {
            let channel = Channel::new(move |_| {
                handler();
                Ok(())
            });
            self.0
                .run_mobile_plugin::<serde_json::Value>("registerListener", Listen { event: event.into(), handler: channel })
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    }

    pub trait MelueAndroidExt<R: Runtime> {
        fn melue_android(&self) -> &MelueAndroid<R>;
    }

    impl<R: Runtime, T: Manager<R>> MelueAndroidExt<R> for T {
        fn melue_android(&self) -> &MelueAndroid<R> {
            self.state::<MelueAndroid<R>>().inner()
        }
    }
}
