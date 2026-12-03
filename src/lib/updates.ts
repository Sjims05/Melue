/**
 * Updating Melue itself: the kit's `followUpdates` (it looks a few seconds after start, every 6 hours and on coming
 * back; asks once nothing else is open; Melue Dev pretends), given Melue's parts. A computer uses Tauri's updater
 * (src-tauri tauri.conf.json `plugins.updater`: the newest stable release's latest.json, signed, so only an update
 * signed with Melue's key installs); after the update the new version says so (main.ts: New in Melue, or a note).
 *
 * On a phone (src-tauri phone_update.rs) the release's APK is downloaded and handed to Android's installer, which asks
 * and installs it (only when it's signed like the installed app); the first time, Android wants Melue allowed to install
 * apps (its screen opens; then Update again, without downloading again).
 */
import { getVersion } from '@tauri-apps/api/app'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { followUpdates, fromTauriUpdater, newer, updates, type FoundUpdate } from '@kael/kit'
import { library } from '@/library'
import { firstStart } from '@/lib/firstStart'
import { afterUpdate, whatsNew } from '@/components/whatsNew/whatsNew'
import { isMobile } from '@/platform'

export { checkForUpdate, setAskForUpdates, updates } from '@kael/kit'

/** "Ask when an update is found" (shared across devices: settings/sharedSettings.ts). */
const ASK_SETTING = 'update_ask'

/** "Ask when an update is found", as saved (on unless switched off); the kit's `updates.ask` follows it. */
export async function readAskForUpdates() {
  updates.ask = (await library.setting(ASK_SETTING).catch(() => null)) !== '0'
  return updates.ask
}

/** A phone: the newest release's APK, and whether it was downloaded already (allowing installs was asked). */
let apk: { url: string; size: number } | null = null
let downloaded = false

/** A phone's update: the newest release, when newer, with its APK handed to Android's installer. */
async function findOnPhone(): Promise<FoundUpdate | null> {
  const release = await invoke<{ version: string; notes: string; url: string; size: number } | null>('update_latest_release')
  if (!release || !newer(release.version, await getVersion())) return null
  if (apk?.url !== release.url) downloaded = false
  apk = { url: release.url, size: release.size }
  const file = apk
  return {
    version: release.version,
    notes: release.notes,
    async install(progress, installing) {
      if (downloaded) progress(1)
      const stop = await listen<{ done: number; total: number }>('update-download', (e) => {
        progress(e.payload.total ? e.payload.done / e.payload.total : null)
      })
      try {
        if (downloaded) await invoke('update_install_downloaded')
        else await invoke('update_install_apk', { url: file.url, size: file.size })
        downloaded = true
        // Android's installer is asking; installing replaces Melue (open it again after).
        installing()
      } catch (e) {
        // Android's screen to allow it is open (the kit says so): the file is here already.
        if (String(e).includes('allow')) downloaded = true
        throw e
      } finally {
        stop()
      }
    },
  }
}

/** Once, at start. */
export function followMelueUpdates() {
  return followUpdates({
    app: 'Melue',
    version: getVersion,
    isDev: () => invoke<boolean>('app_is_dev'),
    find: isMobile
      ? findOnPhone
      : fromTauriUpdater(
          async () => (await import('@tauri-apps/plugin-updater')).check(),
          async () => (await import('@tauri-apps/plugin-process')).relaunch(),
        ),
    ask: { read: readAskForUpdates, write: (on) => library.setSetting(ASK_SETTING, on ? '1' : '0').then(() => {}) },
    phone: isMobile,
    busy: () => firstStart.open || whatsNew.open,
    // As the new version would, once started again: every feature and question in the lists as new in it, and a
    // made-up question.
    pretendInstalled: async (version) => afterUpdate(version, '0.0.0', true, await getVersion()),
  })
}
