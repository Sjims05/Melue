/**
 * Melue's keyboard shortcuts (a computer; the list: the kit's ShortcutsDialog, opened with ?), on the kit's startKeys:
 * it has the general ones (the pages, the arrows (with Melue's song rows and cards), Tab, the menu key, a bug report,
 * closing a dialog first), Melue adds the player's and Up next's. The volume shortcuts that work anywhere come here
 * too (src-tauri shortcuts.rs). Escape goes back (the kit's DesktopFrame), Ctrl+Space and / open Search (TopSearch.vue).
 */
import { listen } from '@tauri-apps/api/event'
import { reactive } from 'vue'
import { router } from '@/router'
import { current, cycleRepeat, like, next, nowPlaying, position, previous, seek, setVolume, toggleShuffle, togglePlay, volumeStep } from '@/player/nowPlaying'
import { upNextOpen } from '@/player/upNext'
import { startKeys, type ShortcutGroup } from '@kael/kit/shell'
import { pages, ROWS } from '@/shells/pages'

export { keyRightClicks, shortcuts } from '@kael/kit/shell'

/** The shortcuts, as the list shows them (`keys`: each a key, or keys pressed together). */
export const SHORTCUTS: ShortcutGroup[] = [
  {
    group: 'Playing',
    items: [
      { keys: [['Space']], what: 'Play / pause' },
      { keys: [['Shift', '←'], ['Shift', '→']], what: 'Back / forward 5 seconds (held: on and on)' },
      { keys: [['Ctrl', '←'], ['Ctrl', '→']], what: 'Previous / next song' },
      { keys: [['+'], ['−']], what: 'Volume up / down' },
      { keys: [['L']], what: 'Like the song playing' },
      { keys: [['S']], what: 'Shuffle' },
      { keys: [['R']], what: 'Repeat' },
    ],
  },
  {
    group: 'Going places',
    items: [
      { keys: [['↑'], ['↓']], what: 'The page above / below (Home, Library, Playlists, Now playing, Settings)' },
      { keys: [['→']], what: 'Into the page (where you were on it)' },
      { keys: [['←'], ['Esc']], what: 'Back out to the pages (← from the page’s left edge)' },
      { keys: [['Shift', '↑'], ['Shift', '↓']], what: 'The page above / below, from anywhere' },
      { keys: [['Ctrl', '1–5']], what: 'Those pages, by number' },
      { keys: [['Ctrl', '↑'], ['Ctrl', '↓']], what: 'Scroll up / down' },
      { keys: [['Ctrl', 'Space'], ['/']], what: 'Search' },
      { keys: [['Q']], what: 'Up next (again: closed, back where you were)' },
      { keys: [['Y']], what: 'Lyrics full size (again: closed)' },
      { keys: [['Esc']], what: 'Close, or back' },
      { keys: [['?']], what: 'These shortcuts' },
      { keys: [['Ctrl', 'Shift', 'B']], what: 'Report a bug' },
    ],
  },
  {
    group: 'In a page',
    items: [
      { keys: [['↑'], ['↓'], ['←'], ['→']], what: 'The nearest thing that way: a song, a card, a button, a setting' },
      { keys: [['Enter']], what: 'Play the song, open the card' },
      { keys: [['Shift', 'Enter']], what: 'Pick a song up to move it (Up next, a playlist): ↑ / ↓, then Enter (Esc: back)' },
      { keys: [['M']], what: 'The menu of what’s selected (also Shift+F10, the Menu key)' },
    ],
  },
]

/** The volume keys were used (when): the player bar shows the volume a moment (VolumeButton.vue). */
export const volumeFlash = reactive({ at: 0 })

// ---- Q: Up next, from anywhere, and back where you were.
let upNextFrom: { path: string; el: HTMLElement | null } | null = null
function toggleUpNext() {
  const here = router.currentRoute.value
  if (here.name === 'now-playing' && upNextOpen.value) {
    upNextOpen.value = false
    const from = upNextFrom
    upNextFrom = null
    if (from && from.path !== here.fullPath) router.push(from.path).then(() => setTimeout(() => from.el?.focus({ preventScroll: true }), 400))
    else from?.el?.focus({ preventScroll: true })
    return
  }
  upNextFrom = { path: here.fullPath, el: document.activeElement as HTMLElement | null }
  router.push({ path: '/now-playing', query: { queue: 'open' } })
  // Once it's open and in view: its first song.
  setTimeout(() => document.querySelector<HTMLElement>('#up-next [role=listitem][tabindex="0"]')?.focus({ preventScroll: true }), 700)
}

// ---- Y: the lyrics full size, and closed again.
function toggleLyrics() {
  const here = router.currentRoute.value
  if (here.name === 'now-playing' && 'lyrics' in here.query) router.back()
  else if (current.value) router.push({ path: '/now-playing', query: { lyrics: '1' } })
}

/** The volume a step up or down, shown a moment. */
function volume(up: boolean) {
  const state = nowPlaying.state
  if (!state) return
  setVolume((state.volume ?? 1) + (up ? volumeStep() : -volumeStep()))
  volumeFlash.at = Date.now()
}

const playing = () => !!nowPlaying.state

/**
 * Space and Shift+← / →, where nothing else has them: play / pause (not on a button: Space presses it; with the
 * lyrics full size always: the button that opened them, or one of theirs, may have the focus), and 5 seconds back /
 * forward.
 */
function plain(e: KeyboardEvent): boolean {
  if (!playing()) return false
  const here = router.currentRoute.value
  const lyricsFull = here.name === 'now-playing' && 'lyrics' in here.query
  const onButton = !lyricsFull && (e.target as HTMLElement | null)?.closest?.('button, a, [role=button], [role=switch], [role=checkbox]')
  if (e.key === ' ' && !onButton) {
    togglePlay()
    return true
  }
  if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && e.shiftKey) {
    seek(Math.max(0, position.value + (e.key === 'ArrowLeft' ? -1 : 1) * 5))
    return true
  }
  return false
}

let started = false
let stopShortcuts: Promise<(() => void) | undefined> | undefined
/** Once (the computer's frame). */
export function startHotkeys() {
  started = true
  startKeys({
    router,
    pages: () => pages.value,
    units: '.cover-card',
    rowButtons: '[data-song]',
    rows: ROWS,
    ctrl: [
      { key: 'ArrowLeft', run: previous },
      { key: 'ArrowRight', run: next },
    ],
    keys: [
      { key: '+', when: playing, run: () => volume(true) },
      { key: '=', when: playing, run: () => volume(true) },
      { key: '-', when: playing, run: () => volume(false) },
      { key: 'l', when: () => !!current.value, run: () => like(Number(current.value!.id), !current.value!.liked) },
      { key: 's', when: playing, run: toggleShuffle },
      { key: 'r', when: playing, run: cycleRepeat },
      { key: 'q', run: toggleUpNext },
      { key: 'y', run: toggleLyrics },
    ],
    plain,
  })
  if (stopShortcuts) return
  // Shortcuts that work anywhere (src-tauri shortcuts.rs): the volume ones come here, for its steps and to show it.
  stopShortcuts = listen<string>('shortcut', ({ payload }) => {
    if (payload === 'volumeUp' || payload === 'volumeDown') volume(payload === 'volumeUp')
  }).catch(() => undefined)
}

// Development: a changed file reloads this module (or one it uses); the keys move to the new one (the kit's startKeys
// takes the new setup). Left alone, the old ones would act on the old modules.
if (import.meta.hot) {
  if (import.meta.hot.data.started) startHotkeys()
  import.meta.hot.dispose((data) => {
    data.started = started
    stopShortcuts?.then((stop) => stop?.())
  })
}
