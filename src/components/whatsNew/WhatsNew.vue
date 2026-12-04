<script setup lang="ts">
/**
 * New in Melue (whatsNew.ts), the kit's NewIn: the new features (each live on its stage), then the new questions (the
 * first-start guide's cards, saved as picked). All changes opens the changelog over it.
 */
import { NewIn } from '@kael/kit'
import TasteCards from '@/components/firstStart/TasteCards.vue'
import { versions } from '@/lib/whatsNew'
import { isDesktop } from '@/platform'
import { newTastes, whatsNew } from './whatsNew'
</script>

<template>
  <NewIn v-model:open="whatsNew.open" app="Melue" :features="whatsNew.features" :version="whatsNew.version" :versions="versions" :window-buttons="isDesktop">
    <template v-if="newTastes.length" #more>
      <h1 class="text-3xl font-bold tracking-tight phone:text-[28px]">{{ newTastes.length === 1 ? 'A new setting' : 'New settings' }}</h1>
      <p class="mt-3 text-[15px] text-muted-foreground">Pick what suits you. Any of them can be changed in Settings.</p>
      <TasteCards :tastes="newTastes" />
    </template>
  </NewIn>
</template>
