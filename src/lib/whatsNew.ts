/**
 * What's new: CHANGELOG.md (each version's section, newest first; the release notes too), read by the kit into
 * versions for its What's new dialog (About, and New in Melue's All changes). Apart from main.ts, so the first screen
 * doesn't load the whole changelog.
 */
import { readChangelog } from '@kael/kit'
import changelog from '../../CHANGELOG.md?raw'

/** The versions in CHANGELOG.md, newest first. */
export const versions = readChangelog(changelog)
