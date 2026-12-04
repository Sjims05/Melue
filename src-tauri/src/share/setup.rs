//! Setting up the share: the kit's (kael_kit::share::setup: where it is, [`ShareSetup`], its password in one of the
//! [`PasswordStores`], opening and trying it), with Melue's own parts: the setup saved in the library's settings (the
//! `sync_share` setting, which also makes sync available) with the library folder the share syncs into.
//!
//! Two kinds: an SMB share Melue logs in to itself (every platform), or on desktop a network drive the
//! system has already connected (the system logs in, so there's no password). A drive can be copied from
//! like the SMB share, or played straight from: then the drive itself is the synced library folder.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::secrets::PasswordStore;
use super::Share;
use crate::library::sync::SHARE_SETTING;
use crate::library::{Folder, FolderKind, Library};

pub use kael_kit::share::setup::{connect, open, open_quick, test, Opener, PasswordStores, SetupError, ShareSetup, PASSWORD_KEY};

/// The share as set up: saved in the library's settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareSettings {
    #[serde(flatten)]
    pub setup: ShareSetup,
    /// The library folder the share syncs into (for a streamed drive: the drive itself).
    pub sync_folder_id: i64,
}

/// Where the synced music goes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFolderChoice {
    pub kind: FolderKind,
    pub location: String,
}

impl Library {
    /// The share as set up, or None (also for a setting that isn't a setup, e.g. the spike's old test value).
    pub fn share_settings(&self) -> Result<Option<ShareSettings>, String> {
        Ok(self.setting(SHARE_SETTING)?.and_then(|json| serde_json::from_str(&json).ok()))
    }

    fn save_share_settings(&self, settings: Option<&ShareSettings>) -> Result<(), String> {
        let json = match settings {
            Some(settings) => serde_json::to_string(settings).map_err(|e| e.to_string())?,
            None => String::new(),
        };
        self.set_setting(SHARE_SETTING, &json)
    }
}

/// Sets up the share: tries it, keeps the password where its setup says, makes the sync folder (for a
/// streamed drive: the drive) the synced library folder, and saves the setup. A previous synced folder that
/// isn't this one becomes a normal folder (its songs stay).
pub fn set_up(
    library: &Library,
    stores: &PasswordStores,
    opener: &Opener,
    setup: ShareSetup,
    password: Option<&str>,
    sync_folder: Option<SyncFolderChoice>,
) -> Result<ShareSettings, SetupError> {
    test(opener, &setup, password)?;
    match &setup {
        ShareSetup::Smb { password_store, .. } => {
            let password = password.ok_or_else(|| SetupError::from("the share's password is needed".to_string()))?;
            stores.keep(*password_store, password)?;
        }
        ShareSetup::Drive { .. } => stores.forget(),
    }
    let folder: Folder = match (&setup, sync_folder) {
        (ShareSetup::Drive { path, stream: true }, _) => library.add_synced_folder(FolderKind::Path, path, Some("Share"))?,
        (_, Some(choice)) => library.add_synced_folder(choice.kind, &choice.location, Some("Synced music"))?,
        (_, None) => return Err("where should the synced music go? Choose a folder".to_string().into()),
    };
    let previous = library.share_settings()?;
    if let Some(old) = &previous {
        if old.sync_folder_id != folder.id {
            let _ = library.set_folder_synced(old.sync_folder_id, false);
        }
    }
    // Another share or folder: what was synced from the old one says nothing about the new one.
    let same = previous.as_ref().is_some_and(|old| old.sync_folder_id == folder.id && old.setup.same_place(&setup));
    if !same {
        library.forget_all_synced()?;
    }
    let settings = ShareSettings { setup, sync_folder_id: folder.id };
    library.save_share_settings(Some(&settings))?;
    Ok(settings)
}

/// A new password (changed, or asked for again after a start): tried first, then kept in `store` (or where
/// it was kept).
pub fn set_password(
    library: &Library,
    stores: &PasswordStores,
    opener: &Opener,
    password: &str,
    store: Option<PasswordStore>,
) -> Result<ShareSettings, SetupError> {
    let mut settings = library.share_settings()?.ok_or(SetupError::NotSetUp)?;
    let ShareSetup::Smb { password_store, .. } = &mut settings.setup else {
        return Err("a network drive has no password in Melue (the system logs in)".to_string().into());
    };
    let store = store.unwrap_or(*password_store);
    *password_store = store;
    test(opener, &settings.setup, Some(password))?;
    stores.keep(store, password)?;
    library.save_share_settings(Some(&settings))?;
    Ok(settings)
}

/// Removes the share: its setup and password. The synced folder stays in the library as a normal folder,
/// with its songs.
pub fn remove(library: &Library, stores: &PasswordStores) -> Result<(), SetupError> {
    if let Some(settings) = library.share_settings()? {
        let _ = library.set_folder_synced(settings.sync_folder_id, false);
    }
    stores.forget();
    library.forget_all_synced()?;
    library.save_share_settings(None)?;
    Ok(())
}

/// The share's home address (an address or a name; None: none). Nothing else changes (the sync's records stay).
pub fn set_home_host(library: &Library, home_host: Option<&str>) -> Result<ShareSettings, String> {
    let mut settings = library.share_settings()?.ok_or("no share is set up")?;
    settings.setup.set_home_host(home_host)?;
    library.set_setting(SHARE_SETTING, &serde_json::to_string(&settings).map_err(|e| e.to_string())?)?;
    Ok(settings)
}

/// The share, ready to use (with its password from where it's kept), and its setup.
pub fn current(library: &Library, stores: &PasswordStores, opener: &Opener) -> Result<(ShareSettings, Box<dyn Share>), SetupError> {
    let settings = library.share_settings()?.ok_or(SetupError::NotSetUp)?;
    let share = connect(&settings.setup, stores, opener)?;
    Ok((settings, share))
}

/// The share's password, where it's kept (None: a share without one, or not given yet).
pub fn share_password(library: &Library, stores: &PasswordStores) -> Result<Option<String>, String> {
    Ok(match library.share_settings()? {
        Some(ShareSettings { setup: ShareSetup::Smb { password_store, .. }, .. }) => stores.of(password_store).get(PASSWORD_KEY)?,
        _ => None,
    })
}

/// Whether the password has to be asked for before the share can be used.
pub fn needs_password(library: &Library, stores: &PasswordStores) -> Result<bool, String> {
    Ok(library.share_settings()?.is_some_and(|s| stores.needs_password(&s.setup)))
}

/// The default sync folder on desktop: `Music/Melue` (created).
/// The synced music's folder in Music on a computer. Melue Dev (a development build: lib.rs IDENTITY) has its own, so the two never share one (each would
/// treat the other's songs as its own share's: copying, or removing, the other's).
pub const SYNC_FOLDER_NAME: &str = if cfg!(debug_assertions) { "Melue Dev" } else { "Melue" };

pub fn default_sync_folder(music: &Path) -> Result<String, String> {
    let folder = music.join(SYNC_FOLDER_NAME);
    std::fs::create_dir_all(&folder).map_err(|e| format!("can't create {}: {e}", folder.display()))?;
    Ok(folder.to_string_lossy().into_owned())
}
