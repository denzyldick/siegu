<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import type { Person, PersonShare } from '@/types/person';
import { useSettingsStore } from '@/stores/settings';
import { useSyncStore } from '@/stores/sync';
import { startPersonShare, stopPersonShare, listPersonShares } from '@/services/tauri';
import ProUpsell from '@/components/shared/ProUpsell.vue';

const props = defineProps<{
  modelValue: boolean;
  person: Person | null;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
}>();

const settingsStore = useSettingsStore();
const syncStore = useSyncStore();

const loading = ref(false);
const starting = ref(false);
const stoppingId = ref<number | null>(null);
const error = ref<string | null>(null);
const shares = ref<PersonShare[]>([]);
const selectedDeviceId = ref<string | null>(null);

/** Linked devices that can receive a share — never this device itself. */
const recipientDevices = computed(() => syncStore.devices.filter((d) => d.id !== 'host'));

/** This person's shares, active first. */
const personShares = computed(() => {
  if (!props.person) return [];
  const id = String(props.person.id);
  return shares.value
    .filter((s) => s.person_id === id)
    .sort((a, b) => Number(b.active) - Number(a.active));
});

const activeShares = computed(() => personShares.value.filter((s) => s.active));

function close(): void {
  emit('update:modelValue', false);
}

async function refresh(): Promise<void> {
  if (!props.person) return;
  loading.value = true;
  error.value = null;
  try {
    await settingsStore.loadProConfig();
    const [loaded] = await Promise.all([listPersonShares(), syncStore.loadDevices()]);
    shares.value = loaded;
    if (selectedDeviceId.value === null && recipientDevices.value.length > 0) {
      selectedDeviceId.value = recipientDevices.value[0].id;
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function startSharing(): Promise<void> {
  if (!props.person || !selectedDeviceId.value) return;
  starting.value = true;
  error.value = null;
  try {
    await startPersonShare(String(props.person.id), selectedDeviceId.value);
    await refresh();
  } catch (e) {
    // The backend error is user-facing already ("person sharing requires
    // Pro …", "unknown recipient device …") — show it as-is.
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    starting.value = false;
  }
}

async function stopSharing(share: PersonShare): Promise<void> {
  stoppingId.value = share.id;
  error.value = null;
  try {
    await stopPersonShare(share.id);
    await refresh();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    stoppingId.value = null;
  }
}

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      selectedDeviceId.value = null;
      void refresh();
    }
  },
  // Also runs on mount, so the dialog loads its data when mounted open.
  { immediate: true },
);
</script>

<template>
  <v-dialog
    :model-value="modelValue"
    max-width="480"
    transition="scale-transition"
    @update:model-value="(v: boolean) => emit('update:modelValue', v)"
  >
    <v-card class="rounded-xl pa-2 elevation-24 overflow-hidden border" color="surface">
      <div class="pa-6">
        <div class="d-flex align-center justify-space-between mb-2">
          <h3 class="text-h5 font-weight-black text-high-emphasis">
            {{ $t('people.share_title', { name: person?.name }) }}
          </h3>
          <v-btn icon="mdi-close" variant="text" size="small" @click="close"></v-btn>
        </div>

        <p class="text-body-2 text-medium-emphasis mb-6">
          {{ $t('people.share_desc', { name: person?.name }) }}
        </p>

        <!-- Free tier: the upsell, not a dead share form. -->
        <template v-if="!settingsStore.hasProAccess">
          <ProUpsell
            class="mb-4"
            :trial-available="settingsStore.trialAvailable"
            :trial-ended="settingsStore.trialEnded"
            @start-trial="settingsStore.startTrial"
          />
        </template>

        <template v-else>
          <div v-if="loading" class="d-flex align-center justify-center py-8">
            <v-progress-circular indeterminate size="24" width="2" />
          </div>

          <template v-else>
            <!-- Active shares for this person. -->
            <div v-if="activeShares.length > 0" class="mb-6">
              <div
                v-for="share in activeShares"
                :key="share.id"
                class="d-flex align-center ga-3 rounded-xl border pa-3 mb-2"
              >
                <v-icon color="success">mdi-check-circle-outline</v-icon>
                <div class="flex-grow-1 min-width-0">
                  <div class="text-body-2 font-weight-bold text-high-emphasis text-truncate">
                    {{
                      $t('people.share_active', {
                        device: share.recipient_name || share.recipient_device_id,
                      })
                    }}
                  </div>
                  <div class="text-caption text-disabled">
                    {{
                      share.pending_count > 0
                        ? $t('people.share_pending', { count: share.pending_count })
                        : $t('people.share_up_to_date')
                    }}
                  </div>
                </div>
                <v-btn
                  variant="text"
                  size="small"
                  color="error"
                  :loading="stoppingId === share.id"
                  :aria-label="$t('people.share_stop')"
                  @click="stopSharing(share)"
                >
                  {{ $t('people.share_stop') }}
                </v-btn>
              </div>
            </div>

            <!-- Start a new share to another device. -->
            <div v-if="recipientDevices.length > 0">
              <label class="text-caption font-weight-bold text-disabled mb-2 d-block px-1">{{
                $t('people.share_recipient')
              }}</label>
              <v-select
                v-model="selectedDeviceId"
                :items="recipientDevices"
                item-title="name"
                item-value="id"
                variant="outlined"
                density="comfortable"
                class="mb-4"
                hide-details
              ></v-select>
              <v-btn
                block
                size="x-large"
                variant="flat"
                class="rounded-xl text-none font-weight-bold py-7 elevation-2 siegu-btn"
                color="primary"
                :loading="starting"
                :disabled="!selectedDeviceId"
                @click="startSharing"
              >
                {{ $t('people.share_start') }}
              </v-btn>
            </div>
            <div v-else class="rounded-xl border pa-4 text-center">
              <div class="text-body-2 font-weight-bold text-high-emphasis mb-1">
                {{ $t('people.share_no_devices') }}
              </div>
              <div class="text-caption text-disabled">
                {{ $t('people.share_no_devices_desc') }}
              </div>
            </div>
          </template>
        </template>

        <v-alert
          v-if="error"
          type="error"
          variant="tonal"
          density="compact"
          class="mt-4"
          closable
          @click:close="error = null"
        >
          {{ error }}
        </v-alert>
      </div>
    </v-card>
  </v-dialog>
</template>
