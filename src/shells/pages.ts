/**
 * What both shells give the kit's frames (DesktopFrame, PhoneFrame): the main pages (the side dots; Melue Dev adds Dev),
 * Melue's mark for the top bars, and what a row is for keeping the place on a resize (a song row).
 */
import { computed } from 'vue'
import { MAIN_PAGES } from '@/router'

export { default as mark } from '@/assets/melue-mark.png'

export const pages = computed(() => MAIN_PAGES.map((p) => ({ path: p.path, label: p.meta.main ?? '' })))

export const ROWS = '[data-song-row]'
