<script setup lang="ts">
import { ref, watch, computed } from 'vue';
import type { Person, FaceNameSuggestion } from '@/types/person';
import { getFaceImageSrc } from '@/composables/useMediaUtils';

const props = defineProps<{
  modelValue: boolean;
  activeFace: Person | null;
  people: Person[];
  suggestion: FaceNameSuggestion | null;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  save: [faceId: number | string, name: string];
  skip: [unnamedPersonId: string];
}>();

const newName = ref('');
const awaitingInput = ref(false);

const suggestedName = computed(() => props.suggestion?.suggested_person_name ?? '');
const similarityPercent = computed(() =>
  props.suggestion ? Math.round(props.suggestion.similarity * 100) : 0,
);

// Use the suggestion's own face image when activeFace isn't set (e.g. opening
// from "Suggest names" instead of clicking a face card).
const faceImageSrc = computed(() => {
  if (props.activeFace) {
    return getFaceImageSrc(
      props.activeFace.representative_crop,
      props.activeFace.encoded,
    );
  }
  if (props.suggestion) {
    return getFaceImageSrc(
      props.suggestion.representative_crop,
      props.suggestion.representative_encoded,
    );
  }
  return null;
});

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      newName.value = '';
      awaitingInput.value = false;
    }
  },
);

function handleSave(): void {
  const name = awaitingInput.value ? newName.value : suggestedName.value;
  if (!name) return;
  // Use the face card's representative_face_id when available; otherwise fall
  // back to the suggestion's unnamed_person_id (opened from "Suggest names").
  const faceId =
    props.activeFace?.representative_face_id ?? props.suggestion?.unnamed_person_id;
  if (faceId === null || faceId === undefined) return;
  emit('save', faceId, name);
}

function handleSkip(): void {
  if (props.suggestion) {
    emit('skip', props.suggestion.unnamed_person_id);
  }
}

function askToChangeName(): void {
  awaitingInput.value = true;
  newName.value = suggestedName.value;
}
</script>

<template>
  <v-dialog
    :model-value="modelValue"
    max-width="440"
    transition="dialog-bottom-transition"
    @update:model-value="(v: boolean) => emit('update:modelValue', v)"
  >
    <v-card class="rounded-xl pa-2 elevation-24 border" color="surface">
      <div class="pa-6">
        <div class="d-flex align-center justify-space-between mb-8">
          <h3 class="text-h5 font-weight-black text-high-emphasis">
            {{ $t('people.who_is_this') }}
          </h3>
          <v-btn
            icon="mdi-close"
            variant="text"
            size="small"
            @click="emit('update:modelValue', false)"
          ></v-btn>
        </div>

        <div class="text-body-2 text-disabled mb-4 text-center">
          {{ suggestion ? $t('people.suggestion_hint') : $t('people.name_dialog_hint') }}
        </div>

        <div class="d-flex justify-center mb-8">
          <v-avatar size="160" color="surface-light" class="border elevation-2">
            <v-img
              v-if="faceImageSrc"
              :src="faceImageSrc"
              cover
            ></v-img>
          </v-avatar>
        </div>

        <!-- Suggestion confirmation -->
        <div v-if="suggestion && !awaitingInput" class="mb-6">
          <div class="text-subtitle-1 font-weight-bold text-high-emphasis mb-2 text-center">
            {{ $t('people.is_this_person', { name: suggestedName }) }}
          </div>
          <div
            class="text-caption text-medium-emphasis text-center mb-5"
            :class="{
              'text-success': similarityPercent >= 80,
              'text-warning': similarityPercent < 80,
            }"
          >
            {{ $t('people.similarity', { pct: similarityPercent }) }}
          </div>

          <div class="d-flex justify-center ga-3">
            <v-btn
              block
              variant="tonal"
              size="large"
              class="rounded-xl text-none font-weight-bold py-7"
              color="primary"
              @click="handleSave"
            >
              {{ $t('people.yes') }}
            </v-btn>
            <v-btn
              block
              variant="tonal"
              size="large"
              class="rounded-xl text-none font-weight-bold py-7"
              color="secondary"
              @click="handleSkip"
            >
              {{ $t('people.no') }}
            </v-btn>
          </div>

          <div class="d-flex justify-center mt-4">
            <v-btn text size="small" color="primary" @click="askToChangeName">
              {{ $t('people.change_name') }}
            </v-btn>
          </div>
        </div>

        <!-- Manual name input -->
        <div v-if="awaitingInput || !suggestion" class="mb-6">
          <v-text-field
            v-model="newName"
            :label="$t('people.name_placeholder')"
            variant="outlined"
            density="comfortable"
            class="mb-5"
            autofocus
            hide-details
            @keyup.enter="handleSave"
          ></v-text-field>

          <div class="d-flex justify-center ga-3">
            <v-btn
              block
              variant="flat"
              size="large"
              class="rounded-xl text-none font-weight-bold elevation-2 py-7"
              color="primary"
              :disabled="!newName"
              @click="handleSave"
            >
              {{ $t('people.confirm_identity') }}
            </v-btn>
            <v-btn
              block
              variant="tonal"
              size="large"
              class="rounded-xl text-none font-weight-bold py-7"
              color="secondary"
              @click="emit('update:modelValue', false)"
            >
              {{ $t('common.cancel') }}
            </v-btn>
          </div>
        </div>
      </div>
    </v-card>
  </v-dialog>
</template>
