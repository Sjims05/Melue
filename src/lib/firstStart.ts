/**
 * The first-start guide (FirstStartGuide.vue, on the kit's WelcomeGuide): shown once on each device, when Melue starts
 * without a share set up (a fresh start; a device that syncs already has been through it, or doesn't need it). About
 * shows it again (the kit's `showWelcome`), and Melue Dev's Dev page too. "Seen" is a library setting.
 */
import { invoke } from '@tauri-apps/api/core'
import { setUpWelcome, showWelcomeOnce } from '@kael/kit'
import { library } from '@/library'

/** Seen (finished or skipped) on this device. */
const DONE = 'firstStart.done'

setUpWelcome({
  isDone: async () => (await library.setting(DONE)) === '1',
  markDone: async () => void (await library.setSetting(DONE, '1')),
})

/** At start: the guide, if it's this device's first start and no share is set up yet. */
export function showFirstStartOnce() {
  return showWelcomeOnce(() => invoke<boolean>('library_sync_available').catch(() => true))
}
