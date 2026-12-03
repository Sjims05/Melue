/**
 * Report a bug: the kit's (`openReport`, `<ReportDialog />`: the note, the review with everything personal replaced
 * by placeholders, sent as a public issue on Melue's GitHub, kept to send later, or copied), given Melue's parts: its
 * commands (src-tauri report/: scrub with the library's names, the log, keeping reports and sending them later, by
 * this device or another one signed in through the share), its pages as kinds, the screen's song lists, cards and the
 * player, and the sync and library state. With "Keep a screenshot with reports" on, the window is captured as the
 * report opens (kept on the device and the share, never sent).
 */
import { getVersion } from '@tauri-apps/api/app'
import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import { reactive } from 'vue'
import { setUpReports, type Replaced, type SavedReport } from '@kael/kit'
import { library } from '@/library'
import { nowPlaying, position } from '@/player/nowPlaying'
import { router } from '@/router'
import { troubleshootingDetails } from '@/settings/troubleshooting'
import { pageKind } from './trail'

export { openReport, reporting, type SavedReport } from '@kael/kit'

/** "Keep a screenshot with reports" (this device's own; off unless switched on). */
const SCREENSHOT_SETTING = 'report_screenshot'
export const reportSettings = reactive({ keepScreenshots: false })

export async function readScreenshotSetting() {
  reportSettings.keepScreenshots = (await library.setting(SCREENSHOT_SETTING).catch(() => null)) === '1'
  return reportSettings.keepScreenshots
}
export async function setKeepScreenshots(on: boolean) {
  reportSettings.keepScreenshots = on
  await library.setSetting(SCREENSHOT_SETTING, on ? '1' : '0').catch(() => {})
}

export const listReports = () => invoke<SavedReport[]>('reports_list').catch(() => [] as SavedReport[])
/** The sent reports' issues looked at on GitHub (closed ones go a week after): the list again. */
export const checkReports = () => invoke<SavedReport[]>('reports_check')
/** Deleted here and from the share (not sent; a sent one's issue stays on GitHub). */
export const deleteReport = (id: string) => invoke<void>('report_delete', { id })

const visible = (el: Element) => !!(el as HTMLElement).offsetParent && !el.closest('[inert], [aria-hidden=true]')
const time = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

/** Melue's part of the screen in words: the song lists and cards by count, and the player. */
function screen(): string[] {
  const lines: string[] = []
  const pages = [...document.querySelectorAll<HTMLElement>('[data-scroller]')].filter((el) => el.offsetParent && !el.closest('[inert]'))
  const page = pages[pages.length - 1]
  if (page) {
    for (const list of page.querySelectorAll('[role=list]')) {
      if (!visible(list)) continue
      const rows = list.querySelectorAll('[data-song-row]').length
      const total = Number(list.getAttribute('aria-rowcount') || list.getAttribute('data-count')) || rows
      if (rows) lines.push(`A list of ${total} song${total === 1 ? '' : 's'}${total > rows ? ` (${rows} drawn)` : ''}`)
    }
    for (const grid of page.querySelectorAll('.cover-grid')) {
      if (visible(grid)) lines.push(`Cards: ${grid.querySelectorAll('.cover-card').length}`)
    }
  }
  const state = nowPlaying.state
  if (state && state.duration) {
    lines.push(
      `Player: ${state.isPlaying ? 'playing' : 'paused'} at ${time(position.value)} of ${time(state.duration)}` +
        ` · shuffle ${state.shuffle ? 'on' : 'off'} · repeat ${state.repeatMode} · volume ${Math.round((state.volume ?? 1) * 100)}%`,
    )
  } else lines.push('Player: nothing playing')
  return lines
}

/** From the start (main.ts). */
export function setUpMelueReports() {
  setUpReports({
    app: 'Melue',
    version: getVersion,
    isDev: () => invoke<boolean>('app_is_dev'),
    page: () => pageKind(router.currentRoute.value),
    screen,
    state: {
      title: 'The sync and the library',
      // Its first lines are the version and the device, said in the report already.
      read: async () => (await troubleshootingDetails()).split('\n').filter((l) => !/^Melue |^Device: /.test(l)).join('\n'),
    },
    log: () => invoke<string>('report_log'),
    scrub: (text) => invoke<{ text: string; replaced: Replaced[] }>('report_scrub', { text, extra: [] }),
    account: () => invoke<string | null>('github_account'),
    createIssue: (title, body) => invoke<string>('github_create_issue', { title, body }),
    save: (report) => invoke('report_save', { report }),
    discard: (id) => invoke('report_discard', { id }),
    screenshot: async (id) => (await readScreenshotSetting()) && invoke<boolean>('report_screenshot', { id }),
    signIn: () => router.push({ path: '/settings', query: { setting: 'connections.github' } }),
    openUrl: (url) => void openUrl(url),
    kinds: ['song', 'artist', 'album', 'playlist'],
  })
}
