<script setup lang="ts">
/**
 * The phone's menu drawer: the kit's (`openMenu`: up from the bottom, what it's about at the top, the actions, a
 * choice's ✓), with Melue's own Add to playlist: on a song's menu it turns the drawer into the list of playlists (✓ on
 * those that have the song; New playlist… first), with a way back. The song comes in the menu's `extra.song`.
 */
import { closeMenu, connectMenus, drawerMenu, MenuDrawer } from '@kael/kit'
import { Check, ChevronLeft, ListMusic, Plus } from '@lucide/vue'
import { inject, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { PLAYLIST_PICKER, type PlaylistChoice, type Song } from '@/components/songs'

connectMenus(useRouter())
const picker = inject(PLAYLIST_PICKER, null)
const song = () => drawerMenu.value?.extra?.song as Song | undefined

// Add to playlist: the playlists, in the drawer.
const choosing = ref<PlaylistChoice[] | null>(null)
watch(drawerMenu, () => (choosing.value = null))

/** The drawer's actions: Add to playlist on a song stays in the drawer (true). */
function intercept(action: string): boolean {
  const s = song()
  if (action !== 'addToPlaylist' || !s || !picker) return false
  picker
    .list(s)
    .catch(() => [])
    .then((list) => (choosing.value = list))
  return true
}
function addTo(id: number | 'new') {
  const s = song()
  if (!s || !picker) return
  closeMenu(() => (id === 'new' ? picker.create(s) : picker.add(s, id)))
}
</script>

<template>
  <MenuDrawer :intercept="intercept">
    <template v-if="choosing" #head="{ menu }">
      <button type="button" class="-ml-2 grid size-10 flex-none place-items-center" aria-label="Back to the menu" @click="choosing = null">
        <ChevronLeft class="size-5" />
      </button>
      <span class="flex min-w-0 flex-col">
        <span class="truncate text-[15px] font-semibold">Add to playlist</span>
        <span class="truncate text-[13px] text-muted-foreground">{{ menu.title }}</span>
      </span>
    </template>
    <template v-if="choosing" #body>
      <button type="button" class="flex h-12 w-full items-center gap-4 px-5 text-left text-[15px]" @click="addTo('new')"><Plus class="size-5" />New playlist…</button>
      <button v-for="c in choosing" :key="c.id" type="button" class="flex h-12 w-full items-center gap-4 px-5 text-left text-[15px]" @click="addTo(c.id)">
        <ListMusic class="size-5 text-muted-foreground" />
        <span class="min-w-0 flex-1 truncate">{{ c.name }}</span>
        <Check v-if="c.has" class="size-5" aria-label="Has this song" />
      </button>
    </template>
  </MenuDrawer>
</template>
