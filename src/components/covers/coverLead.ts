/** A cover at the top of a phone's menu drawer (the kit's `openMenu({ lead })`): `lead: coverLead({ image })`. */
import type { Component } from 'vue'
import Cover from './Cover.vue'
import type { CoverColors } from './coverRecipe'

export interface CoverLook {
  image?: string
  colors?: CoverColors
  icon?: Component
  collage?: readonly (string | CoverColors)[]
  placeholder?: Component
}

export const coverLead = (look: CoverLook) => ({ is: Cover, props: { ...look } })
