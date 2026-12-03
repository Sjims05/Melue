//! Your devices: each Melue writes `.melue/devices/<device id>.json` on the share when something about it changes (it
//! starts, its network addresses change, its name or "Let other devices play here" changes) and when it quits: its
//! name, a computer or a phone, its version, whether others may play on it, where it can be reached (its network
//! addresses and its server's port), and whether it's running. Not every minute: that was a write to the share around
//! the clock, which kept a NAS's disks from ever sleeping and woke a phone's Wi-Fi each time.
//!
//! Whether one is online now is asked of the device itself (its `/ping`, as Connect device does), when the devices are
//! listed (Across devices, Connect device): the file only says it's running, and a phone swiped away, or a Melue that
//! crashed, never says it stopped. Running but not answering: offline, and Connect device says a firewall may be in
//! the way. Settings, Across devices, lists them.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::Allow;
use crate::library::{now_ms, Library};
use crate::share::{Share, ShareError};
use crate::sync::handoff;
use kael_kit::guard::Locked;

/// The devices' files on the share.
const DIR: &str = ".melue/devices";
/// How often this device looks at whether its file needs writing again (its addresses changed, or the last write
/// failed): here only, nothing on the share unless it does.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// A device's file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    pub device_id: String,
    pub name: String,
    /// "computer" or "phone".
    pub kind: String,
    pub version: String,
    /// When it wrote this (its own clock).
    pub seen_ms: i64,
    /// It's running (false: it said it quit). Whether it answers now is asked of it (`with_answers`). (Named "online"
    /// in the file, as older Melues wrote and read it.)
    pub online: bool,
    /// "Let other devices play here".
    pub allow: Allow,
    /// Where its server can be reached: its IPv4 addresses (home network, VPN) and port.
    #[serde(default)]
    pub addresses: Vec<String>,
    #[serde(default)]
    pub port: Option<u16>,
}

/// A device as Across devices shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Online: it answered just now (`with_answers`); before asking, that its file says it's running.
    pub online: bool,
    /// When it was last there, on this device's clock: now when it answered, else when it last wrote its file (it
    /// started or quit, or changed something).
    pub last_seen_ms: i64,
    pub allow: Allow,
    pub addresses: Vec<String>,
    pub port: Option<u16>,
    /// This device.
    pub this: bool,
}

/// The devices, from their files and when the share wrote each (`files`), as seen by device `me` (this one online;
/// the others as their files say: running or not, see `with_answers`): this one first, then the online ones, then the
/// newest.
pub fn devices(files: &[(Presence, i64)], me: &str) -> Vec<Device> {
    // How far the share's clock is ahead of this device's: from this device's own file.
    let ahead = files.iter().find(|(p, _)| p.device_id == me).map_or(0, |(p, written)| written - p.seen_ms);
    let mut all: Vec<Device> = files
        .iter()
        .map(|(p, written)| Device {
            id: p.device_id.clone(),
            name: p.name.clone(),
            kind: p.kind.clone(),
            online: p.online || p.device_id == me,
            last_seen_ms: written - ahead,
            allow: p.allow,
            addresses: p.addresses.clone(),
            port: p.port,
            this: p.device_id == me,
        })
        .collect();
    sort(&mut all);
    all
}

/// This one first, then the online ones, then the newest.
fn sort(devices: &mut [Device]) {
    devices.sort_by(|a, b| b.this.cmp(&a.this).then(b.online.cmp(&a.online)).then(b.last_seen_ms.cmp(&a.last_seen_ms)));
}

/// The devices as they are now: each other one that's running asked whether it's there (all at once, a couple of
/// seconds at most), online only when it answered (`last_seen_ms` now). Those not running aren't asked.
pub fn with_answers(app: &AppHandle, mut devices: Vec<Device>) -> Vec<Device> {
    let now = now_ms();
    let asking: Vec<(usize, std::thread::JoinHandle<bool>)> = devices
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.this && d.online)
        .map(|(i, d)| {
            let (app, device) = (app.clone(), d.clone());
            (i, std::thread::spawn(move || super::server::answers(&app, &device).is_ok()))
        })
        .collect();
    for (i, asked) in asking {
        let answered = asked.join().unwrap_or(false);
        devices[i].online = answered;
        if answered {
            devices[i].last_seen_ms = now;
        }
    }
    sort(&mut devices);
    devices
}

/// This device's file now.
fn this_device(app: &AppHandle, online: bool) -> Result<Presence, String> {
    let library = app.state::<Library>();
    Ok(Presence {
        device_id: handoff::device_id(&library)?,
        name: handoff::settings(app)?.device_name.unwrap_or_default(),
        kind: if cfg!(mobile) { "phone" } else { "computer" }.into(),
        version: app.package_info().version.to_string(),
        seen_ms: now_ms(),
        online,
        allow: super::settings(app)?.allow,
        addresses: addresses(),
        port: super::server::port(),
    })
}

/// This device's IPv4 addresses on its networks (not loopback): where the others can reach it.
fn addresses() -> Vec<String> {
    let mut all: Vec<String> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip) if !ip.is_link_local() => Some(ip.to_string()),
            _ => None,
        })
        .collect();
    all.sort();
    all.dedup();
    all
}

fn write(app: &AppHandle, share: &dyn Share, online: bool) -> Result<(), String> {
    let me = this_device(app, online)?;
    share.create_dir_all(DIR)?;
    share.write(&format!("{DIR}/{}.json", me.device_id), &serde_json::to_vec_pretty(&me).map_err(|e| e.to_string())?)?;
    Ok(())
}

/// Every device's file, with when the share wrote it.
fn read_all(share: &dyn Share) -> Result<Vec<(Presence, i64)>, String> {
    let list = |dir: &str| match share.list(dir) {
        Ok(entries) => Ok(entries.into_iter().filter(|e| e.name.ends_with(".json")).collect::<Vec<_>>()),
        Err(ShareError::NotFound { .. }) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    };
    let mut all: Vec<(Presence, i64)> =
        list(DIR)?.into_iter().filter_map(|e| Some((serde_json::from_slice::<Presence>(&share.read_listed(&e).ok()?).ok()?, e.modified_ms))).collect();
    // A device from before devices said they're online (an older Melue, one removed since): known from its library
    // data, so it can be seen, and forgotten.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        device_id: String,
        device_name: String,
        #[serde(default)]
        mobile: Option<serde_json::Value>,
    }
    for entry in list(crate::sync::data::DIR)? {
        if all.iter().any(|(p, _)| entry.name == format!("{}.json", p.device_id)) {
            continue;
        }
        let Some(data) = share.read_listed(&entry).ok().and_then(|bytes| serde_json::from_slice::<Data>(&bytes).ok()) else { continue };
        let kind = if data.mobile.is_some() { "phone" } else { "computer" };
        let presence = Presence {
            device_id: data.device_id,
            name: data.device_name,
            kind: kind.into(),
            version: String::new(),
            seen_ms: entry.modified_ms,
            online: false,
            allow: Allow::On,
            addresses: Vec::new(),
            port: None,
        };
        all.push((presence, entry.modified_ms));
    }
    Ok(all)
}

/// Forgets one of your devices (an old one, a Melue removed): its files on the share go (it said it's online, its
/// library data, its playback), so it isn't counted or offered anywhere. One still in use comes back as it syncs.
#[tauri::command(async)]
pub fn remote_forget_device(app: AppHandle, id: String) -> Result<(), String> {
    if id == handoff::device_id(&app.state::<Library>())? {
        return Err("that’s this device".into());
    }
    crate::sync::shared::with_share(&app, |share| {
        for dir in [DIR, crate::sync::data::DIR, handoff::DIR] {
            let path = format!("{dir}/{id}.json");
            if share.stat(&path).map_err(|e| e.to_string())?.is_some() {
                share.delete(&path).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })?;
    // The others' data and the lists that count devices follow.
    crate::sync::data::soon(&app);
    Ok(())
}

/// Whether Melue may use the share now for this (a share set up; not "Nothing" on mobile data).
fn may_use_share(app: &AppHandle) -> bool {
    let library = app.state::<Library>();
    library.sync_available().unwrap_or(false)
        && !library.sync_settings().is_ok_and(|s| crate::sync::mobile::waits_for_wifi(app, &s))
}

/// Writes this device's file (`online` false: it's quitting). Whether it's on the share now.
fn announce(app: &AppHandle, online: bool) -> bool {
    if !may_use_share(app) {
        return false;
    }
    match crate::sync::shared::with_share(app, |share| write(app, share, online)) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("melue: devices: can't say this device is {}: {e}", if online { "running" } else { "leaving" });
            false
        }
    }
}

/// What the file says, apart from when it was written: whether writing it again would tell the others anything.
fn what_it_says(p: &Presence) -> Presence {
    Presence { seen_ms: 0, ..p.clone() }
}

/// The presence thread's wake-up: a change to tell the others now.
static SOON: Mutex<Option<Sender<()>>> = Mutex::new(None);

/// Tells the others now (a setting changed; the server is taking connections), not at the next look.
pub fn announce_soon() {
    if let Some(soon) = SOON.locked().as_ref() {
        let _ = soon.send(());
    }
}

/// Melue is closing: the others hear it's gone.
pub fn leave(app: &AppHandle) {
    announce(app, false);
}

/// The presence thread (setup): this device's file now, then again only when what it says changes (looked at here
/// every minute: its addresses, another network), when asked (`announce_soon`), or until a write gets through (the
/// share away, or not set up yet).
pub fn start(app: &AppHandle) {
    let (sender, wake) = mpsc::channel::<()>();
    *SOON.locked() = Some(sender);
    let app = app.clone();
    std::thread::Builder::new()
        .name("melue-presence".into())
        .spawn(move || kael_kit::guard::keep_running("presence", move || {
            // What's on the share now (None: nothing written yet, or the last write failed).
            let mut written: Option<Presence> = None;
            let mut asked = true;
            loop {
                let now = this_device(&app, true).ok().map(|p| what_it_says(&p));
                if asked || now.is_none() || now != written {
                    written = if announce(&app, true) { now } else { None };
                }
                asked = match wake.recv_timeout(LOOK_EVERY) {
                    Ok(()) => true,
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
            }
        }))
        .expect("the presence thread");
}

/// Your devices as their files say (the others: running or not; see `with_answers`): this one first.
pub fn all(app: &AppHandle) -> Result<Vec<Device>, String> {
    if !app.state::<Library>().sync_available()? {
        return Ok(Vec::new());
    }
    let me = handoff::device_id(&app.state::<Library>())?;
    let files = crate::sync::shared::with_share(app, read_all)?;
    Ok(devices(&files, &me))
}

/// One of your devices, by its id (as its file says).
pub fn device(app: &AppHandle, id: &str) -> Result<Option<Device>, String> {
    Ok(all(app)?.into_iter().find(|d| d.id == id))
}

/// Your devices (Across devices, Connect device), online as they answer now.
#[tauri::command(async)]
pub fn remote_devices(app: AppHandle) -> Result<Vec<Device>, String> {
    Ok(with_answers(&app, all(&app)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(id: &str, seen_ms: i64, online: bool) -> Presence {
        Presence {
            device_id: id.into(),
            name: id.into(),
            kind: "computer".into(),
            version: "0.6.1".into(),
            seen_ms,
            online,
            allow: Allow::On,
            addresses: vec!["192.168.1.10".into()],
            port: Some(47821),
        }
    }

    #[test]
    fn running_as_the_files_say_on_the_shares_clock() {
        // The share's clock is 5 s ahead of this device's (its own file says so).
        let files = [
            (file("me", 1_000_000, true), 1_005_000),
            // Running since its start an hour ago (no file written since: none needed): running, however old.
            (file("phone", 0, true), 1_005_000 - 3_600_000),
            // It said it's leaving.
            (file("old pc", 0, false), 1_005_000),
            // This device's own file isn't needed to be there: this one is always online.
        ];
        let seen = devices(&files, "me");
        let line: Vec<(&str, bool, bool)> = seen.iter().map(|d| (d.id.as_str(), d.online, d.this)).collect();
        assert_eq!(line, [("me", true, true), ("phone", true, false), ("old pc", false, false)]);
        assert_eq!(seen[1].last_seen_ms, 1_000_000 - 3_600_000, "when it wrote its file, on this device's clock");
    }

    #[test]
    fn a_file_is_written_again_only_when_it_says_something_new() {
        let now = file("me", 1_000, true);
        let later = Presence { seen_ms: 61_000, ..now.clone() };
        assert_eq!(what_it_says(&now), what_it_says(&later), "only its time: nothing to write");
        let moved = Presence { addresses: vec!["10.0.0.4".into()], ..later.clone() };
        assert_ne!(what_it_says(&now), what_it_says(&moved), "another network: written");
        let renamed = Presence { name: "Laptop".into(), ..later };
        assert_ne!(what_it_says(&now), what_it_says(&renamed));
    }
}
