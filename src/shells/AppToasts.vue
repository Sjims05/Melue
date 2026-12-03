<script setup lang="ts">
/**
 * The kit's toasts with Melue's connection pill under them (RemotePill.vue: toasts come above it), and over a phone's
 * full-size lyrics, above their controls and the lyrics' fade (NowPlayingPage.vue).
 */
import { Toasts, usePhone } from '@kael/kit'
import RemotePill from '@/components/player/RemotePill.vue'

const phone = usePhone()
</script>

<template>
  <Toasts class="[html[data-lyrics-full]_&]:bottom-[calc(env(safe-area-inset-bottom)+8.5rem)]">
    <RemotePill :phone="phone" />
  </Toasts>
</template>
