<script setup lang="ts">
/**
 * A long list of songs (the whole library) that only draws the rows on screen: the kit's VirtualList (it scrolls with
 * the page's `[data-scroller]`, draws a screen's worth above and below, optional headings where they change: A–Z,
 * `slide`: a new order glides into place). The rows are the usual SongRow: the playing song highlighted with its
 * bars, ▶ ♥ ⋯.
 */
import { usePhone } from '@kael/kit'
import { VirtualList } from '@kael/kit/list'
import SongRow from './SongRow.vue'
import { provideBadgeLevels } from './badgeFit'
import type { Song, SongAction, SongMenuPlace } from './songMenu'

defineProps<{
  songs: Song[]
  /** Each song's heading (a letter); one shows before the first song of each. None: no headings. */
  headingOf?: (song: Song) => string
  /** The song playing (or paused on). */
  currentId?: Song['id'] | null
  /** Playing, not paused. */
  playing?: boolean
  place?: SongMenuPlace
  /** A number before each song, in the queue's place (its play count, the date it was added), and what it means. */
  numberOf?: (song: Song) => { text: string; title: string }
  /** The next new order glides into place (Most played after a play), instead of jumping. */
  slide?: boolean
}>()
// Its rows' device badges and notes: words or icons, all together (badgeFit.ts).
provideBadgeLevels()
const emit = defineEmits<{
  /** `via`: its play button, or a double-click on the row. */
  play: [song: Song, via: 'button' | 'doubleClick']
  pause: []
  like: [song: Song, liked: boolean]
  action: [song: Song, action: SongAction]
}>()

// A song row's height. The keys within the list: lib/hotkeys.ts (listKey, which scrolls on to draw the rows past the end).
const ROW = usePhone() ? 60 : 68
const keyOf = (song: Song) => song.key ?? song.id
</script>

<template>
  <VirtualList :items="songs" :key-of="keyOf" :row-height="ROW" :heading-of="headingOf" :slide="slide">
    <template #row="{ item }">
      <SongRow
        :song="item"
        :number="numberOf?.(item).text"
        :number-title="numberOf?.(item).title"
        wide-number
        :current="item.id === currentId"
        :playing="playing"
        :place="place"
        @play="(via) => emit('play', item, via)"
        @pause="emit('pause')"
        @like="(liked) => emit('like', item, liked)"
        @action="(action) => emit('action', item, action)"
      />
    </template>
  </VirtualList>
</template>
