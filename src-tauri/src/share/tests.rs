//! The real NAS (opt-in: `cargo test real_nas -- --ignored`): the kit's SMB share against the share the development
//! app is connected to. (The share's other tests are the kit's.)

use kael_kit::share::smb::{SmbConfig, SmbShare};
use kael_kit::share::{Share, ShareError};

/// The share the development app is connected to: its library's share setting (read only), and the password from
/// the system's secure store, where the app keeps it. Err: why it can't be used (no development app here, no SMB
/// share set up, its password not kept). The test works in a folder of its own on it, removed afterwards.
fn nas() -> Result<(SmbConfig, String), String> {
    use super::secrets::{PasswordStore, Secrets};
    use super::setup::{ShareSettings, ShareSetup, PASSWORD_KEY};
    let appdata = std::env::var_os("APPDATA").ok_or("no APPDATA folder")?;
    let library = std::path::PathBuf::from(appdata).join(crate::IDENTITY).join("library.db");
    let conn = rusqlite::Connection::open_with_flags(&library, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("the development app's library ({}): {e}", library.display()))?;
    let json: String = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [crate::library::sync::SHARE_SETTING], |r| r.get(0))
        .map_err(|e| format!("no share set up in the development app: {e}"))?;
    let settings: ShareSettings = serde_json::from_str(&json).map_err(|e| format!("its share setting: {e}"))?;
    let ShareSetup::Smb { host, share, folder, user, password_store, home_host } = settings.setup else {
        return Err("its share isn't an SMB share".into());
    };
    if password_store != PasswordStore::Secure {
        return Err("its share's password isn't kept (asked for each time)".into());
    }
    let password = kael_kit::secrets::SystemSecrets::new(super::secrets::SERVICE)
        .get(PASSWORD_KEY)
        .and_then(|password| password.ok_or_else(|| "not kept".into()))
        .map_err(|e| format!("its share's password: {e}"))?;
    let config = SmbConfig { host, home_host, share, folder, user, password, ..Default::default() };
    let test_folder = format!("melue-test-{}-{}", std::process::id(), crate::library::testkit::unique());
    Ok((config, test_folder))
}

/// Removes the test folder afterwards, also when the test fails.
struct CleanUp<'a> {
    share: &'a SmbShare,
    folder: &'a str,
}

impl Drop for CleanUp<'_> {
    fn drop(&mut self) {
        if let Ok(files) = self.share.walk(self.folder) {
            for file in files {
                let _ = self.share.delete(&file.path);
            }
        }
        for dir in [format!("{}/Album", self.folder), self.folder.to_string()] {
            let _ = self.share.delete_empty_dir(&dir);
        }
    }
}

#[test]
#[ignore = "uses the share the development app is connected to (run: cargo test real_nas -- --ignored); works only in its own test folder"]
fn the_real_nas_does_everything() {
    let (config, folder) = nas().unwrap_or_else(|why| panic!("the share the development app is connected to: {why}"));
    let share = SmbShare::new(config.clone()).unwrap();
    share.check().unwrap();
    let clean_up = CleanUp { share: &share, folder: &folder };
    assert_eq!(share.stat(&folder).unwrap(), None, "a fresh test folder");

    let song: Vec<u8> = (0..3 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
    let path = format!("{folder}/Album/01.mp3");
    assert_eq!(share.write_from(&path, &mut &song[..], &mut |_| {}).unwrap(), song.len() as u64);
    assert_eq!(share.read(&path).unwrap(), song);
    share.write(&path, b"replaced").unwrap();
    assert_eq!(share.read(&path).unwrap(), b"replaced");

    share.rename(&path, &format!("{folder}/Album/02.mp3")).unwrap();
    let files: Vec<String> = share.walk(&folder).unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(files, vec![format!("{folder}/Album/02.mp3")], "no temporary files left");
    let entry = share.stat(&format!("{folder}/Album/02.mp3")).unwrap().unwrap();
    assert!(entry.size == 8 && entry.modified_ms > 0);
    assert!(share.free_space().unwrap().is_some_and(|free| free > 0));
    assert!(matches!(share.read(&format!("{folder}/nope.mp3")), Err(ShareError::NotFound { .. })));

    // A wrong password, and a share that isn't there.
    let wrong = SmbShare::new(SmbConfig { password: "not the password".into(), ..config.clone() }).unwrap();
    assert!(matches!(wrong.check(), Err(ShareError::Login { .. })), "{:?}", wrong.check());
    let missing = SmbShare::new(SmbConfig { share: "melue-no-such-share".into(), ..config }).unwrap();
    assert!(matches!(missing.check(), Err(ShareError::NotFound { .. } | ShareError::NoPermission { .. })), "{:?}", missing.check());

    // From a thread of another async runtime (Tauri runs commands that way): reading and writing still work.
    let inside = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
    let read_inside = inside.block_on(async { tokio::spawn(async { "spawned" }).await.unwrap(); share.read(&format!("{folder}/Album/02.mp3")) });
    assert_eq!(read_inside.unwrap(), b"replaced");
    inside.block_on(async { share.write(&format!("{folder}/Album/03.mp3"), b"three") }).unwrap();
    inside.shutdown_background();

    // Nothing of the test is left on the share.
    drop(clean_up);
    assert_eq!(share.stat(&folder).unwrap(), None);
}

#[test]
#[ignore = "uses the share the development app is connected to (run: cargo test real_nas -- --ignored); works only in its own test folder"]
fn the_real_nas_says_when_its_music_changes() {
    let (config, folder) = nas().unwrap_or_else(|why| panic!("the share the development app is connected to: {why}"));
    let share = SmbShare::new(config).unwrap();
    let _clean_up = CleanUp { share: &share, folder: &folder };
    let (changed, noticed) = std::sync::mpsc::channel();
    let watch = share.watch(std::sync::Arc::new(move |path: &str| {
        let _ = changed.send(path.to_string());
    }));
    let watch = watch.unwrap().expect("SMB shares can be watched");
    assert!(watch.alive());
    share.write(&format!("{folder}/Album/new.mp3"), b"a new song").unwrap();
    let path = noticed.recv_timeout(std::time::Duration::from_secs(10)).expect("the NAS said something changed");
    assert!(path.starts_with(&folder), "{path}");
    drop(watch);
}
