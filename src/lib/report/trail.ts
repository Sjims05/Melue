/**
 * A bug report's trail (the kit's `startTrail`: the last pages, clicks, keys, notes and errors, in memory only, never
 * what's typed), told in Melue's words: its pages as kinds, its song rows and cards. Names in it (a button says a
 * song's title) are replaced when the report is made (src-tauri report.rs).
 */
import { describe as describeKit, startTrail, type TrailRoute } from '@kael/kit'
import { router } from '@/router'

/** A page, as a kind ("an album page"): which album isn't the report's business. */
export function pageKind(route: TrailRoute): string {
  const kinds: Record<string, string> = {
    home: 'Home',
    library: 'Library',
    playlists: 'Playlists',
    'now-playing': 'Now playing',
    settings: 'Settings',
    search: 'the search page',
    artist: 'an artist page',
    album: 'an album page',
    folder: 'a folder page',
    playlist: 'a playlist page',
    'auto-playlist': 'an automatic playlist page',
    dev: 'the dev page',
  }
  let kind = kinds[String(route.name)] ?? 'a page'
  if (route.name === 'now-playing' && 'lyrics' in route.query) kind += ' (lyrics full size)'
  if (route.name === 'library' && route.query.tab) kind += ` (${route.query.tab})`
  return kind
}

/** Melue's own clickable things: "a song (row 3)", "a card"; null for the rest (the kit's words). */
function own(target: Element): string | null {
  // Only when the row or card is the nearest clickable thing (its play button is a button).
  const el = target.closest(
    '[data-song-row], .cover-card, [role^=menuitem], [role=switch], [role=tab], [role=radio], [role=option], [role=slider], button, a, input, textarea, select',
  )
  if (!el?.matches('[data-song-row], .cover-card')) return null
  if (el.matches('[data-song-row]')) {
    const rows = [...(el.closest('[role=list]')?.querySelectorAll('[data-song-row]') ?? [])]
    return `a song${rows.length ? ` (row ${rows.indexOf(el) + 1})` : ''}`
  }
  return 'a card'
}

/** What was clicked, in words: `“Shuffle”`, "a song (row 3)", "the switch (Sync at start), was off". */
export const describe = (target: EventTarget | null) => describeKit(target, own)

/** From the start (main.ts). */
export function startMelueTrail() {
  startTrail({ router, pageKind, describe: own })
}
