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
const manualMode = ref(false);

const suggestedName = computed(() => props.suggestion?.suggested_person_name ?? '');
const similarityPercent = computed(() =>
  props.suggestion ? Math.round(props.suggestion.similarity * 100) : 0,
);

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      newName.value = '';
      manualMode.value = !props.suggestion;
    }
  },
);

function handleSave(): void {
  const name = manualMode.value ? newName.value : suggestedName.value;
  if (!name || !props.activeFace) return;
  if (props.activeFace.representative_face_id === null) return;
  emit('save', props.activeFace.representative_face_id, name);
}

function handleSkip(): void {
  if (props.suggestion) {
    emit('skip', props.suggestion.unnamed_person_id);
  }
}

function switchToManual(): void {
  manualMode.value = true;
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
            {{ suggestion ? $t('people.who_is_this') : $t('people.who_is_this') }}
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
              v-if="activeFace"
              :src="getFaceImageSrc(activeFace.representative_crop, activeFace.encoded)"
              cover
            ></v-img>
          </v-avatar>
        </div>

        <!-- Suggestion confirmation mode -->
        <div v-if="suggestion && !manualMode" class="mb-6">
          <div class="text-subtitle-1 font-weight-bold text-high-emphasis mb-2 text-center">
            {{ $t('people.is_this_person', { name: suggestedName }) }}
          </div>
          <div
            class="text-caption text-medium-emphasis text-center mb-4"
            :class="{ 'text-success': similarityPercent >= 80, 'text-warning': similarityPercent < 80 }"
          >
            {{ $t('people.similarity', { pct: similarityPercent }) }}
          </div>

          <div class="d-flex justify-center ga-3">
            <v-btn
              block
              variant="flat"
              size="large"
              class="rounded-xl text-none font-weight-bold py-7"
              color="success"
              @click="handleSave"
            >
              {{ $t('people.yes') }}
            </v-btn>
            <v-btn
              block
              variant="tonal"
              size="large"
              class="rounded-xl text-none font-weight-bold py-7"
              color="error"
              @click="handleSkip"
            >
              {{ $t('people.no') }}
            </v-btn>
            <v-btn
              text
              size="small"
              class="mt-3"
              color="primary"
              @click="switchToManual"
            >
              {{ $t('people.change_name') }}
            </v-btn>
          </div>
        </div>

        <!-- Manual naming mode -->
        <div v-if="manualMode || !suggestion">
          <v-combobox
            v-model="newName"
            :items="people"
            item-title="name"
            item-value="name"
            :return-object="false"
            :placeholder="$t('people.name_placeholder')"
            variant="outlined"
            density="comfortable"
            class="mb-6"
            persistent-placeholder
            autofocus
            hide-details
            @keyup.enter="handleSave"
          >
            <template v-slot:item="{ props: itemProps, item }">
              <v-list-item v-bind="itemProps" class="py-2">
                <template v-slot:prepend>
                  <v-avatar size="32" class="mr-2 border">
                    <v-img :src="getFaceImageSrc(item.representative_crop, item.encoded)"></v-img>
                  </v-avatar>
                </template>
              </v-list-item>
            </template>
          </v-combobox>

          <v-btn
            block
            size="x-large"
            variant="flat"
            class="rounded-xl text-none font-weight-bold elevation-2 py-7"
            color="primary"
            :disabled="!newName"
            @click="handleSave"
          >
            {{ $t('people.confirm_identity') }}
          </v-btn>
        </div>
      </div>
    </v-card>
  </v-dialog>
</template>

<style scoped>
/* No additional scoped styles needed */
</style>
