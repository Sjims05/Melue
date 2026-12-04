<script setup lang="ts">
/**
 * The desktop app: the kit's DesktopFrame (the top bar, the side dots, the main pages kept alive and the pages opened
 * on top sliding over them; Escape goes back) with Melue's parts: the top bar's search and sync status, the player bar
 * at the bottom (except on Now playing), and Melue's dialogs.
 */
import { ConfirmHost, CopyMenu, ReportDialog, UpdateDialog } from '@kael/kit'
import { DesktopFrame, ShortcutsDialog, TopBar } from '@kael/kit/shell'
import { provide } from 'vue'
import { useRoute } from 'vue-router'
import { backLabel, goBack } from '@/router'
import { mark, pages, ROWS } from '../pages'
import { PLAYLIST_PICKER } from '@/components/songs'
import { startNowPlaying } from '@/player/nowPlaying'
import { playlistPicker } from '@/player/playlistPicker'
import { followOnlyHere } from '@/library/onlyHere'
import { followSharedSettings } from '@/settings/sharedSettings'
import DropSongs from '@/settings/DropSongs.vue'
import FirstStartGuide from '@/components/firstStart/FirstStartGuide.vue'
import WhatsNew from '@/components/whatsNew/WhatsNew.vue'
import RemoteAsk from '@/components/player/RemoteAsk.vue'
import { SHORTCUTS, startHotkeys } from '@/lib/hotkeys'
import PlayerBar from './PlayerBar.vue'
import AppToasts from '../AppToasts.vue'
import SyncChip from './SyncChip.vue'
import TopSearch from './TopSearch.vue'

const route = useRoute()
// What's playing, for the player bar and Now playing; the song menus' Add to playlist.
startNowPlaying()
// Which songs are only on this device (their badge, Move to sync).
followOnlyHere()
// Settings shared across devices (sharedSettings.ts).
followSharedSettings()
provide(PLAYLIST_PICKER, playlistPicker)
// The keyboard shortcuts (lib/hotkeys.ts).
startHotkeys()
</script>

<template>
  <DesktopFrame :pages="pages" :rows="ROWS" @back="goBack">
    <!-- Search (Search has its own big field, so its bar has only the sync status) and the sync status. -->
    <template #bar="{ layer }">
      <TopBar app="Melue" :mark="mark" :back="layer ? backLabel : null" @back="goBack">
        <TopSearch v-if="layer?.name !== 'search'" />
        <SyncChip />
      </TopBar>
    </template>
    <!-- Over the page, under the top bar (its window buttons and dragging stay): Now playing's lyrics full size. -->
    <template #over-page><div id="page-overlay" class="contents" /></template>
    <!-- Notes like "Added to the queue", just above the player bar (over any page). -->
    <template #toasts><AppToasts /></template>
    <!-- The player bar, except on Now playing itself (not under a page opened from it): it slides away down. With the
         lyrics full size (?lyrics) it's back: the controls for them. -->
    <template #bottom>
      <div
        class="grid transition-[grid-template-rows] duration-300 ease-[cubic-bezier(.2,.8,.2,1)]"
        :class="route.path === '/now-playing' && !('lyrics' in route.query) ? 'grid-rows-[0fr]' : 'grid-rows-[1fr]'"
      >
        <div class="min-h-0 overflow-hidden"><PlayerBar /></div>
      </div>
    </template>
    <!-- Music files dragged over Melue, on any page: the drop area, then the question. -->
    <DropSongs />
    <!-- An update found: Melue asks (lib/updates.ts). -->
    <UpdateDialog />
    <!-- Copy, for selected text or an error tip (the kit's startCopyMenu, main.ts). -->
    <CopyMenu />
    <!-- Keyboard shortcuts (lib/hotkeys.ts) and their list (?). -->
    <ShortcutsDialog :groups="SHORTCUTS" app="Melue" />
    <!-- Report a bug (About, or Ctrl+Shift+B). -->
    <ReportDialog />
    <FirstStartGuide />
    <WhatsNew />
    <!-- Another device asking to play here (Let other devices play here: Ask first). -->
    <RemoteAsk />
    <!-- Questions asked from anywhere (the kit's ask: a song's Move to sync). -->
    <ConfirmHost />
  </DesktopFrame>
</template>
