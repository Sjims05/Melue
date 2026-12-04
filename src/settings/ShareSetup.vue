<script setup lang="ts">
/**
 * The share (this device's). Not set up: the form: the kit's ShareFields (the address typed any way and shown as it
 * was read, user and password, More options), then where the synced music goes, Connect. An error shows under the
 * field to fix. Set up: the share (its name shortened in the middle, like the status card;
 * the row opens the full path and the synced folder), with Change password and Remove share in its ⋯ menu.
 */
import { Button, Chevron, ConfirmDialog, count, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, EditRow, IconTile, noShareErrors, onPageLoad, parseShareAddress, Reveal, SettingsBadge, SettingsCard, SettingsLabel, SettingsRow, SettingsTip, ShareFields, shareFieldErrors, shareForm, smbSetup, usePhone } from '@kael/kit'
import { Cloud, Ellipsis } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { describeSetupError, share, sync, syncing, type ShareInfo, type SyncFolderChoice } from '@/library/sync'
import { isAndroid, isDesktop, storage } from '@/platform'
import { lastPart, middle, readablePath, shareName } from './format'
import { refreshLibrary } from './libraryState'

// On a phone the share shows by its last folder (the details have all of it).
const phone = usePhone()

// `pretend` (the first-start guide as a new device, Melue Dev): the form as if no share were set up; Connect checks the
// fields, then only says it connected (pretendConnected), saving nothing.
const props = defineProps<{ pretend?: boolean }>()
const emit = defineEmits<{ pretendConnected: [] }>()
const info = ref<ShareInfo | null>(null)
const form = ref(shareForm())
const chosenFolder = ref<SyncFolderChoice | null>(null)
const connecting = ref(false)
const errors = ref(noShareErrors())
const connected = ref(false)
const changingPassword = ref(false)
const removing = ref(false)
const details = ref(false)
const error = ref('')

async function loadInfo() {
  try {
    info.value = await share.info()
  } catch (e) {
    error.value = `Can’t read the share: ${describeSetupError(e)}`
  }
}
onPageLoad(loadInfo)
// Set up or removed elsewhere too (a network folder used as the share: MusicFolders.vue).
watch(() => sync.available, loadInfo)

// Where the synced music goes: desktop Music/Melue unless another folder is chosen; on a phone, a chosen folder.
const syncFolder = computed<SyncFolderChoice | null>(
  () => chosenFolder.value ?? (info.value?.defaultSyncFolder ? { kind: 'path', location: info.value.defaultSyncFolder } : null),
)
async function chooseFolder() {
  const location = await storage.pickMusicFolder()
  if (location) chosenFolder.value = { kind: isAndroid ? 'android_tree' : 'path', location }
}

// Songs already in the chosen folder (src-tauri library/songs_there.rs): those at the share's own places are matched
// up by the first sync (plan.rs: adopt); others stay, so a song also on the share elsewhere would be there twice (a
// folder holding an earlier synced folder, say). Said, with where most
// of them are; on a computer that folder can be taken instead.
const there = ref<{ songs: number; mostIn: string | null; most: number } | null>(null)
watch(
  syncFolder,
  async (folder) => {
    there.value = null
    if (!folder) return
    there.value = await invoke<{ songs: number; mostIn: string | null; most: number }>('library_songs_there', { kind: folder.kind, location: folder.location }).catch(() => null)
  },
  { immediate: true },
)
const thereLine = computed(() => {
  const t = there.value
  if (!t?.songs) return ''
  const where = t.mostIn ? ` (${t.most} of them in “${t.mostIn}”)` : ''
  const instead = t.mostIn && isAndroid ? ` If “${t.mostIn}” is music copied from the share before, choose that folder instead.` : ''
  return `This folder already has ${count(t.songs, 'song')}${where}. Any that are also on the share in the same place are matched up, not copied again. Songs in other places here stay as they are, so a song that’s also on the share somewhere else would show up twice.${instead}`
})
function useMostIn() {
  const folder = syncFolder.value
  if (!folder || !there.value?.mostIn) return
  chosenFolder.value = { kind: folder.kind, location: `${folder.location.replace(/[\\/]+$/, '')}\\${there.value.mostIn}` }
}

async function connect() {
  const setup = smbSetup(form.value)
  if (!setup) return (errors.value = { ...noShareErrors(), address: 'Type the NAS and the share, like nas/music.' })
  if (!syncFolder.value) return (errors.value = { ...noShareErrors(), general: 'Choose where the synced music goes.' })
  if (props.pretend) return emit('pretendConnected')
  connecting.value = true
  try {
    info.value = await share.setUp(setup, form.value.password, syncFolder.value)
    errors.value = noShareErrors()
    form.value.password = ''
    connected.value = true
    await refreshLibrary()
  } catch (e) {
    errors.value = shareFieldErrors(e, parseShareAddress(form.value.address).host)
  } finally {
    connecting.value = false
  }
}

async function changePassword(password: string) {
  error.value = ''
  try {
    info.value = await share.setPassword(password)
    changingPassword.value = false
  } catch (e) {
    error.value = describeSetupError(e)
  }
}

async function remove() {
  error.value = ''
  try {
    info.value = await share.remove()
    connected.value = false
    await refreshLibrary()
  } catch (e) {
    error.value = describeSetupError(e)
  }
}

async function startSync() {
  connected.value = false
  await syncing.now().catch((e) => (error.value = String(e)))
}

const settings = computed(() => info.value?.settings ?? null)

// The whole row opens the details, except its buttons (the ⋯ menu).
function toggleDetails(event: Event) {
  if (!(event.target as HTMLElement).closest('button')) details.value = !details.value
}
</script>

<template>
  <template v-if="info">
    <!-- Not set up: the form. -->
    <template v-if="!settings || pretend">
      <Transition name="drop">
        <SettingsTip v-if="isDesktop" class="mb-3">
          Have your NAS as a drive in Windows (like Z:)? Add it as a music folder to stream straight from it, or set it up below to sync it.
        </SettingsTip>
      </Transition>
      <SettingsLabel mark="This device">Your share</SettingsLabel>
      <SettingsCard>
        <ShareFields v-model="form" app="Melue" :errors="errors" />
        <SettingsRow title="Synced music goes to" :description="syncFolder ? middle(readablePath(syncFolder.location), 44) : 'Choose a folder on this phone: a new one in Music named Melue, say'">
          <Button variant="outline" size="sm" @click="chooseFolder">{{ syncFolder ? 'Change' : 'Choose folder' }}</Button>
        </SettingsRow>
        <Reveal :show="!!thereLine">
          <div class="settings-row" data-row>
            <SettingsTip class="w-full">
              {{ thereLine }}
              <template v-if="there?.mostIn && isDesktop" #action>
                <Button variant="secondary" size="sm" @click="useMostIn">Use “{{ there.mostIn }}”</Button>
              </template>
            </SettingsTip>
          </div>
        </Reveal>
        <div class="settings-row" data-row>
          <Button :disabled="connecting" @click="connect">{{ connecting ? 'Connecting…' : 'Connect to share' }}</Button>
        </div>
      </SettingsCard>
      <Transition name="drop">
        <SettingsTip v-if="errors.general" kind="bad" class="mt-3">{{ errors.general }}</SettingsTip>
      </Transition>
    </template>

    <!-- Set up: the share and where its music goes. -->
    <template v-else>
      <SettingsLabel mark="This device">Your share</SettingsLabel>
      <Transition name="drop">
        <SettingsTip v-if="connected" kind="ok" class="mb-3">
          Connected to {{ shareName(settings) }}
          <template #action><Button size="sm" @click="startSync">Start sync</Button></template>
        </SettingsTip>
      </Transition>
      <SettingsCard>
        <SettingsRow
          :description="info.syncFolder ? middle(readablePath(info.syncFolder.location), 44) : undefined"
          :aria-expanded="details"
          class="cursor-pointer"
          @click="toggleDetails"
        >
          <template #lead><IconTile :icon="Cloud" /></template>
          <template #title>
            {{ phone ? lastPart(shareName(settings)) : middle(shareName(settings)) }}
            <SettingsBadge class="ml-1.5">{{ settings.kind === 'drive' && settings.stream ? 'Streamed' : 'Synced' }}</SettingsBadge>
          </template>
          <DropdownMenu>
            <DropdownMenuTrigger as-child>
              <Button variant="ghost" size="icon-sm" aria-label="The share: more"><Ellipsis /></Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem v-if="settings.kind === 'smb'" @select="changingPassword = !changingPassword">Change password</DropdownMenuItem>
              <DropdownMenuItem variant="destructive" @select="removing = true">Remove share…</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <template #end><Chevron :open="details" /></template>
        </SettingsRow>
        <!-- The details: the full paths, behind the card's details line (like the status card). -->
        <Reveal :show="details" :line="false">
          <div class="mx-4 grid grid-cols-[auto_1fr] gap-x-7 gap-y-2 pb-3 text-[13.5px]">
            <div class="settings-details-line col-span-2 mb-1" />
            <span class="font-medium">Share</span>
            <span class="break-all text-muted-foreground">{{ shareName(settings) }}</span>
            <template v-if="info.syncFolder">
              <span class="font-medium">Synced to</span>
              <span class="break-all text-muted-foreground">{{ readablePath(info.syncFolder.location, true) }}</span>
            </template>
          </div>
        </Reveal>
        <Reveal :show="changingPassword">
          <EditRow title="New password" type="password" @save="changePassword" @cancel="changingPassword = false" />
        </Reveal>
      </SettingsCard>
    </template>
  </template>
  <Transition name="drop">
    <SettingsTip v-if="error" kind="bad" class="mt-3">{{ error }}</SettingsTip>
  </Transition>

  <ConfirmDialog
    v-model:open="removing"
    title="Remove the share?"
    text="Syncing stops on this device. The synced folder stays, with its songs."
    action="Remove share"
    danger
    @confirm="remove"
  />
</template>
