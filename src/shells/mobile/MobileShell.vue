<script setup lang="ts">
/**
 * The phone app: the kit's PhoneFrame (the pages as on a computer, a page on top swiped away to the right, the bottom
 * tabs) with Melue's parts: the top bar's sync status (and Melue Dev's way to the dev page), the mini player above the
 * tabs, Now playing sliding up over everything from it, and pulling a main page down to sync (or, without a share, to
 * scan the music folders).
 */
import { House, Library, ListMusic, Search, Settings, Wrench } from '@lucide/vue'
import { provide, watch } from 'vue'
import { PLAYLIST_PICKER } from '@/components/songs'
import { followOnlyHere } from '@/library/onlyHere'
import { followSharedSettings } from '@/settings/sharedSettings'
import { ConfirmHost, devBuild, isDark, ReportDialog, toast } from '@kael/kit'
import { PhoneFrame, PhoneTopBar } from '@kael/kit/shell'
import { invoke } from '@tauri-apps/api/core'
import NowPlayingPage from '@/pages/NowPlayingPage.vue'
import { startNowPlaying } from '@/player/nowPlaying'
import { playlistPicker } from '@/player/playlistPicker'
import { library } from '@/library'
import { describeSyncFailure, sync, syncing, type SyncFailure } from '@/library/sync'
import { backLabel, goBack, router } from '@/router'
import AppToasts from '../AppToasts.vue'
import { mark, pages, ROWS } from '../pages'
import SyncChip from '../desktop/SyncChip.vue'
import MiniPlayer from './MiniPlayer.vue'
import MenuDrawer from './MenuDrawer.vue'
import FirstStartGuide from '@/components/firstStart/FirstStartGuide.vue'
import WhatsNew from '@/components/whatsNew/WhatsNew.vue'
import RemoteAsk from '@/components/player/RemoteAsk.vue'

// The phone's status and navigation bars: icons for Melue's theme (dark icons while it's light), not the phone's.
watch(isDark, (dark) => invoke('set_bar_icons', { dark }).catch(() => {}), { immediate: true })
// What's playing; the song menus' Add to playlist; which songs are only on this device.
startNowPlaying()
followOnlyHere()
// Settings shared across devices (sharedSettings.ts).
followSharedSettings()
provide(PLAYLIST_PICKER, playlistPicker)

const TABS = [
  { path: '/', label: 'Home', icon: House },
  { path: '/library', label: 'Library', icon: Library },
  { path: '/playlists', label: 'Playlists', icon: ListMusic },
  { path: '/search', label: 'Search', icon: Search },
  { path: '/settings', label: 'Settings', icon: Settings },
]
const NOW_PLAYING = { path: '/now-playing', title: 'Now playing' }

/** Pulled down: a sync with the share (the music, likes, playlists, settings), or without one, a scan of the folders. */
async function refresh() {
  if (!sync.available) return void (await library.scan())
  try {
    await syncing.now()
  } catch (e) {
    const kind = (e as SyncFailure)?.kind
    // Tapped: Settings at the sync's status, where its problem and fix are.
    const show = () => router.push({ path: '/settings', query: { setting: 'sync.status' } })
    if (kind !== 'cancelled' && kind !== 'running') toast(`Can't sync: ${describeSyncFailure(e)}`, undefined, undefined, show)
  }
}
</script>

<template>
  <PhoneFrame :pages="pages" :tabs="TABS" :sheet="NOW_PLAYING" :refresh="refresh" :rows="ROWS" @back="goBack">
    <template #bar="{ layer }">
      <PhoneTopBar app="Melue" :mark="mark" :back="layer ? backLabel : null" @back="goBack">
        <SyncChip />
        <!-- Melue Dev: a way to the dev page (its tests and tools). -->
        <RouterLink v-if="devBuild && !layer" to="/dev" class="grid size-10 place-items-center text-muted-foreground" aria-label="Developer page">
          <Wrench class="size-4" />
        </RouterLink>
      </PhoneTopBar>
    </template>
    <!-- Notes like "Added to the queue": above the mini player, or at Now playing's bottom. -->
    <template #toasts><AppToasts /></template>
    <template #above-tabs><MiniPlayer /></template>
    <template #sheet><KeepAlive><NowPlayingPage /></KeepAlive></template>
    <!-- Menus: up from the bottom (⋯, a long press). -->
    <MenuDrawer />
    <!-- Report a bug (About). -->
    <ReportDialog />
    <FirstStartGuide />
    <WhatsNew />
    <!-- Another device asking to play here (Let other devices play here: Ask first). -->
    <RemoteAsk />
    <ConfirmHost />
  </PhoneFrame>
</template>
