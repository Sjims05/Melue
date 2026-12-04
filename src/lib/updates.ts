/**
 * Updating Melue itself: the kit's `followUpdates` (it looks a few seconds after start, every 6 hours and on coming
 * back; asks once nothing else is open; Melue Dev pretends), given Melue's parts. A computer uses Tauri's updater
 * (src-tauri tauri.conf.json `plugins.updater`: the newest stable release's latest.json, signed, so only an update
 * signed with Melue's key installs); after the update the new version says so (main.ts: New in Melue, or a note).
 *
 * On a phone (the kit's `fromApk`, src-tauri phone_update.rs) the release's APK is downloaded and handed to Android's
 * installer, which asks and installs it (only when it's signed like the installed app); the first time, Android wants
 * Melue allowed to install apps (its screen opens; then Update again, without downloading again).
 */
import { getVersion } from '@tauri-apps/api/app'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { followUpdates, fromApk, fromTauriUpdater, updates, welcome, type ApkRelease } from '@kael/kit'
import { library } from '@/library'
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

/** A phone: the newest release's APK (src-tauri phone_update.rs), downloaded, then handed to Android's installer. */
const onPhone = fromApk({
  version: getVersion,
  latest: () => invoke<ApkRelease | null>('update_latest_release'),
  async download(apk, progress) {
    const stop = await listen<{ done: number; total: number }>('update-download', (e) => progress(e.payload.total ? e.payload.done / e.payload.total : null))
    try {
      await invoke('update_download_apk', { url: apk.url, size: apk.size })
    } finally {
      stop()
    }
  },
  install: () => invoke('update_install_downloaded'),
})

/** Once, at start. */
export function followMelueUpdates() {
  return followUpdates({
    app: 'Melue',
    version: getVersion,
    isDev: () => invoke<boolean>('app_is_dev'),
    find: isMobile
      ? onPhone
      : fromTauriUpdater(
          async () => (await import('@tauri-apps/plugin-updater')).check(),
          async () => (await import('@tauri-apps/plugin-process')).relaunch(),
        ),
    ask: { read: readAskForUpdates, write: (on) => library.setSetting(ASK_SETTING, on ? '1' : '0').then(() => {}) },
    phone: isMobile,
    busy: () => welcome.open || whatsNew.open,
    // As the new version would, once started again: every feature and question in the lists as new in it, and a
    // made-up question.
    pretendInstalled: async (version) => afterUpdate(version, '0.0.0', true, await getVersion()),
  })
}
