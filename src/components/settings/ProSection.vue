<template>
  <v-card
    variant="flat"
    color="surface"
    rounded="xl"
    class="mb-6 border overflow-hidden"
    data-tour="settings-pro"
  >
    <v-card-item class="py-4">
      <template v-slot:prepend>
        <v-avatar color="surface" size="32" class="mr-3">
          <v-icon color="on-surface" size="small">mdi-crown-outline</v-icon>
        </v-avatar>
      </template>
      <v-card-title class="text-h6 text-high-emphasis font-weight-bold">{{
        $t('settings.pro')
      }}</v-card-title>
    </v-card-item>

    <v-card-text class="pt-2">
      <v-alert
        v-if="isPro"
        variant="tonal"
        color="success"
        rounded="lg"
        icon="mdi-check-decagram"
        class="mb-4"
      >
        <div class="text-body-2 font-weight-bold">{{ $t('pro.active_title') }}</div>
        <div class="text-caption text-medium-emphasis">{{ $t('pro.active_desc') }}</div>
      </v-alert>

      <template v-else>
        <v-alert
          v-if="trialActive"
          variant="tonal"
          color="primary"
          rounded="lg"
          icon="mdi-timer-outline"
          class="mb-4"
          data-test="pro-trial-banner"
        >
          <div class="text-body-2 font-weight-bold">
            {{
              trialDaysLeft === 1
                ? $t('pro.trial_banner_one')
                : $t('pro.trial_banner', { days: trialDaysLeft })
            }}
          </div>
          <div class="text-caption text-medium-emphasis">
            {{ $t('pro.trial_banner_desc') }}
          </div>
        </v-alert>

        <v-alert
          v-if="trialActive && trialReminderDue"
          variant="tonal"
          color="warning"
          rounded="lg"
          icon="mdi-bell-outline"
          class="mb-4"
          data-test="pro-trial-reminder"
        >
          <div class="text-body-2 font-weight-bold">
            {{
              trialDaysLeft === 1
                ? $t('pro.trial_reminder_one')
                : $t('pro.trial_reminder', { days: trialDaysLeft })
            }}
          </div>
          <div class="text-caption text-medium-emphasis">
            <a
              :href="proUrl"
              target="_blank"
              rel="noopener"
              class="font-weight-bold text-primary"
              >{{ $t('pro.cta') }}</a
            >
          </div>
        </v-alert>

        <ProUpsell
          v-if="!trialActive"
          class="mb-4"
          :trial-available="trialAvailable"
          :trial-ended="trialEnded"
          @start-trial="$emit('start-trial')"
        />

        <div class="mb-4">
          <div class="text-subtitle-2 font-weight-bold text-high-emphasis mb-2">
            {{ $t('settings.pro_how_title') }}
          </div>
          <ol class="pro-steps text-body-2 text-medium-emphasis">
            <li>{{ $t('settings.pro_how_step1') }}</li>
            <li>{{ $t('settings.pro_how_step2') }}</li>
            <li>{{ $t('settings.pro_how_step3') }}</li>
          </ol>
        </div>
      </template>

      <v-text-field
        v-if="!isPro"
        v-model="email"
        :label="$t('settings.pro_email')"
        type="email"
        variant="outlined"
        density="comfortable"
        hide-details
        class="mb-4"
        :prepend-inner-icon="'mdi-email-outline'"
      ></v-text-field>

      <v-expand-transition>
        <div v-if="result" class="mb-4">
          <div
            class="d-flex align-center pa-3 rounded-lg border"
            :style="
              result.verified
                ? 'background: rgba(var(--v-theme-success), 0.12)'
                : 'background: rgba(var(--v-theme-error), 0.12)'
            "
          >
            <v-icon size="small" class="mr-2" :color="result.verified ? 'success' : 'error'">
              {{ result.verified ? 'mdi-check-decagram' : 'mdi-alert-circle-outline' }}
            </v-icon>
            <span
              class="text-caption font-weight-bold"
              :style="
                result.verified
                  ? 'color: rgb(var(--v-theme-success))'
                  : 'color: rgb(var(--v-theme-error))'
              "
            >
              {{ resultText }}
            </span>
          </div>
        </div>
      </v-expand-transition>

      <div v-if="!isPro" class="d-flex ga-2 mb-4 flex-wrap">
        <v-btn
          size="small"
          variant="flat"
          color="primary"
          class="px-4 siegu-btn"
          :loading="sending || verifying"
          @click="$emit('verify')"
        >
          <v-icon start size="16">mdi-shield-check-outline</v-icon>
          <span class="font-weight-bold">{{ $t('settings.pro_verify') }}</span>
        </v-btn>
      </div>

      <v-divider class="my-3"></v-divider>

      <v-expand-transition>
        <div v-if="advanced">
          <v-text-field
            v-model="licenseUrl"
            :label="$t('settings.pro_license_url')"
            variant="outlined"
            density="comfortable"
            hide-details
            class="mb-3"
            :prepend-inner-icon="'mdi-web'"
          ></v-text-field>
          <v-btn
            size="small"
            variant="flat"
            color="primary"
            class="px-4 mb-4"
            :loading="saving"
            @click="$emit('save-config')"
          >
            <v-icon start size="16">mdi-content-save-outline</v-icon>
            <span class="font-weight-bold">{{ $t('settings.pro_save_config') }}</span>
          </v-btn>

          <v-divider class="mb-4"></v-divider>

          <div class="d-flex align-center mb-1">
            <v-icon size="16" class="mr-2" color="on-surface">mdi-signal-variant</v-icon>
            <span class="text-subtitle-2 font-weight-bold text-high-emphasis">{{
              $t('settings.signalling')
            }}</span>
          </div>
          <p class="text-caption text-medium-emphasis mb-3" style="line-height: 1.5">
            {{ $t('settings.signalling_url_desc') }}
          </p>

          <v-text-field
            v-model="signallingUrl"
            :label="$t('settings.signalling_url')"
            :placeholder="defaultSignallingUrl"
            variant="outlined"
            density="comfortable"
            hide-details
            class="mb-3"
            :prepend-inner-icon="'mdi-web'"
          ></v-text-field>

          <v-text-field
            v-model="signallingToken"
            :label="$t('settings.signalling_token')"
            :placeholder="$t('settings.signalling_token_placeholder')"
            variant="outlined"
            density="comfortable"
            hide-details
            class="mb-2"
            :prepend-inner-icon="'mdi-key-outline'"
          ></v-text-field>

          <div
            v-if="signalPingResult"
            class="d-flex align-center pa-3 rounded-lg mb-4 border"
            :style="
              signalPingResult.ok
                ? 'background: rgba(var(--v-theme-success), 0.12)'
                : 'background: rgba(var(--v-theme-error), 0.12)'
            "
          >
            <v-icon size="small" class="mr-2" :color="signalPingResult.ok ? 'success' : 'error'">
              {{ signalPingResult.ok ? 'mdi-check-circle-outline' : 'mdi-alert-circle-outline' }}
            </v-icon>
            <span
              class="text-caption font-weight-bold"
              :style="
                signalPingResult.ok
                  ? 'color: rgb(var(--v-theme-success))'
                  : 'color: rgb(var(--v-theme-error))'
              "
            >
              {{ signalPingResult.message }}
            </span>
          </div>

          <div class="d-flex ga-2 mb-4 flex-wrap">
            <v-btn
              size="small"
              variant="flat"
              color="primary"
              class="px-4"
              :loading="signallingTesting"
              :disabled="signallingSaving"
              @click="$emit('test-signalling')"
            >
              <v-icon start size="16">mdi-wifi-check</v-icon>
              <span class="font-weight-bold">{{ $t('settings.signalling_test') }}</span>
            </v-btn>
            <v-btn
              size="small"
              variant="flat"
              color="primary"
              class="px-4"
              :loading="signallingSaving"
              :disabled="signallingTesting"
              @click="$emit('save-signalling')"
            >
              <v-icon start size="16">mdi-content-save-outline</v-icon>
              <span class="font-weight-bold">{{ $t('settings.signalling_save') }}</span>
            </v-btn>
          </div>

          <a
            href="https://github.com/denzyldick/siegu/blob/main/docs/SIGNALLING.md"
            target="_blank"
            class="d-inline-flex align-center text-caption font-weight-medium mb-4"
            style="color: rgb(var(--v-theme-info)); text-decoration: none"
          >
            <v-icon size="14" class="mr-1">mdi-book-open-outline</v-icon>
            {{ $t('settings.signalling_docs') }} →
          </a>

          <v-alert variant="tonal" color="primary" rounded="lg" class="mb-2">
            <div class="d-flex align-center">
              <v-icon size="20" class="mr-3">mdi-cloud-outline</v-icon>
              <div>
                <div class="text-body-2 font-weight-bold">
                  {{ $t('settings.signalling_upsell_title') }}
                </div>
                <div class="text-caption text-medium-emphasis mb-1">
                  {{ $t('settings.signalling_upsell_desc') }}
                </div>
                <div class="text-caption text-medium-emphasis" style="line-height: 1.5">
                  {{ $t('settings.signalling_upsell_benefits') }}
                </div>
              </div>
            </div>
            <template v-slot:append>
              <v-btn
                size="small"
                variant="flat"
                color="primary"
                :href="proUrl"
                target="_blank"
                class="text-none font-weight-bold"
              >
                {{ $t('settings.signalling_upsell_cta') }}
              </v-btn>
            </template>
          </v-alert>

          <v-divider class="my-4"></v-divider>

          <div class="d-flex align-center mb-1">
            <v-icon size="16" class="mr-2" color="on-surface">mdi-swap-horizontal-bold</v-icon>
            <span class="text-subtitle-2 font-weight-bold text-high-emphasis">{{
              $t('settings.turn')
            }}</span>
          </div>
          <p class="text-caption text-medium-emphasis mb-3" style="line-height: 1.5">
            {{ $t('settings.turn_desc') }}
          </p>

          <v-switch
            v-model="turnEnabled"
            color="primary"
            hide-details
            class="mb-3"
            :label="$t('settings.turn_enabled')"
            :loading="turnSaving"
          ></v-switch>

          <div v-if="turnEnabled">
            <v-text-field
              v-model="turnPort"
              :label="$t('settings.turn_port')"
              placeholder="0"
              variant="outlined"
              density="comfortable"
              hide-details
              class="mb-3"
              :prepend-inner-icon="'mdi-counter'"
            ></v-text-field>

            <v-text-field
              v-model="turnPublicHost"
              :label="$t('settings.turn_public_host')"
              :placeholder="$t('settings.turn_public_host_placeholder')"
              variant="outlined"
              density="comfortable"
              hide-details
              class="mb-3"
              :prepend-inner-icon="'mdi-earth'"
            ></v-text-field>

            <p class="text-caption text-medium-emphasis mb-3" style="line-height: 1.5">
              {{ $t('settings.turn_hint') }}
            </p>

            <v-btn
              size="small"
              variant="flat"
              color="primary"
              class="px-4 mb-4"
              :loading="turnSaving"
              @click="$emit('save-turn')"
            >
              <v-icon start size="16">mdi-content-save-outline</v-icon>
              <span class="font-weight-bold">{{ $t('settings.turn_save') }}</span>
            </v-btn>
          </div>
        </div>
      </v-expand-transition>

      <v-btn
        size="small"
        variant="text"
        color="secondary"
        class="text-none px-2"
        @click="advanced = !advanced"
      >
        <v-icon size="16" class="mr-1">{{
          advanced ? 'mdi-chevron-up' : 'mdi-chevron-down'
        }}</v-icon>
        {{ advanced ? $t('settings.pro_advanced_hide') : $t('settings.pro_advanced') }}
      </v-btn>

      <v-dialog v-model="dialogOpen" max-width="420" persistent>
        <v-card variant="flat" color="surface" rounded="xl" class="pa-4">
          <v-card-text>
            <div v-if="verifyDialogSending" class="text-center py-4">
              <v-progress-circular
                indeterminate
                color="primary"
                size="40"
                class="mb-4"
              ></v-progress-circular>
              <div class="text-body-2 font-weight-bold">
                {{ $t('settings.pro_dialog_sending') }}
              </div>
            </div>
            <div v-else class="text-center py-4">
              <v-icon size="44" class="mb-3" :color="result?.verified ? 'success' : 'primary'">
                {{ result?.verified ? 'mdi-check-decagram' : 'mdi-email-fast-outline' }}
              </v-icon>
              <div class="text-body-2 font-weight-bold mb-1">
                {{ $t('settings.pro_dialog_waiting') }}
              </div>
              <p class="text-caption text-medium-emphasis" style="line-height: 1.5">
                {{ $t('settings.pro_dialog_waiting_desc') }} <strong>{{ email }}</strong>
              </p>
              <div
                v-if="verifyDialogVerifying"
                class="d-flex align-center justify-center ga-2 mt-3"
              >
                <v-progress-circular indeterminate size="16" color="primary"></v-progress-circular>
                <span class="text-caption">{{ $t('settings.pro_dialog_watching') }}</span>
              </div>
            </div>
          </v-card-text>
          <v-card-actions class="justify-end">
            <v-btn variant="text" color="secondary" @click="$emit('close-verify-dialog')">
              {{ $t('settings.pro_dialog_close') }}
            </v-btn>
          </v-card-actions>
        </v-card>
      </v-dialog>
    </v-card-text>
  </v-card>
</template>

<script setup lang="ts">
import { ref, watch, computed } from 'vue';
import type { ProStatus } from '@/types/settings';
import type { PingResult } from '@/services/signalling';
import { DEFAULT_SIGNALING_URL } from '@/services/appConfig';
import ProUpsell from '@/components/shared/ProUpsell.vue';

const props = defineProps<{
  email: string;
  sending: boolean;
  verifying: boolean;
  saving: boolean;
  result: ProStatus | null;
  licenseUrl: string;
  proUrl: string;
  signallingUrl: string;
  signallingToken: string;
  signallingTesting: boolean;
  signallingSaving: boolean;
  signalPingResult: PingResult | null;
  turnEnabled: boolean;
  turnPort: string;
  turnPublicHost: string;
  turnSaving: boolean;
  isPro: boolean;
  trialActive: boolean;
  trialDaysLeft: number;
  trialEnded: boolean;
  trialAvailable: boolean;
  trialReminderDue: boolean;
  verifyDialog: boolean;
  verifyDialogSending: boolean;
  verifyDialogVerifying: boolean;
}>();

const emit = defineEmits<{
  'update:email': [value: string];
  'update:licenseUrl': [value: string];
  'update:signallingUrl': [value: string];
  'update:signallingToken': [value: string];
  'update:turnEnabled': [value: boolean];
  'update:turnPort': [value: string];
  'update:turnPublicHost': [value: string];
  verify: [];
  'start-trial': [];
  'close-verify-dialog': [];
  'save-config': [];
  'test-signalling': [];
  'save-signalling': [];
  'save-turn': [];
}>();

const email = ref(props.email);
const licenseUrl = ref(props.licenseUrl);
const advanced = ref(false);
const result = ref(props.result);
const signallingUrl = ref(props.signallingUrl);
const signallingToken = ref(props.signallingToken);
const turnEnabled = ref(props.turnEnabled);
const turnPort = ref(props.turnPort);
const turnPublicHost = ref(props.turnPublicHost);

const defaultSignallingUrl = computed(() => DEFAULT_SIGNALING_URL);
const dialogOpen = computed({
  get: () => props.verifyDialog,
  set: (v: boolean) => {
    if (!v) emit('close-verify-dialog');
  },
});

watch(
  () => props.email,
  (v) => {
    email.value = v;
  },
);
watch(
  () => props.licenseUrl,
  (v) => {
    licenseUrl.value = v;
  },
);
watch(
  () => props.result,
  (v) => {
    result.value = v;
  },
);
watch(
  () => props.signallingUrl,
  (v) => {
    signallingUrl.value = v;
  },
);
watch(
  () => props.signallingToken,
  (v) => {
    signallingToken.value = v;
  },
);
watch(email, (v) => emit('update:email', v));
watch(licenseUrl, (v) => emit('update:licenseUrl', v));
watch(signallingUrl, (v) => emit('update:signallingUrl', v));
watch(signallingToken, (v) => emit('update:signallingToken', v));
watch(turnEnabled, (v) => emit('update:turnEnabled', v));
watch(turnPort, (v) => emit('update:turnPort', v));
watch(turnPublicHost, (v) => emit('update:turnPublicHost', v));

const resultText = computed(() => {
  const r = result.value;
  if (!r) return '';
  if (r.verified) return 'Pro unlocked';
  if (r.error === 'not_paid') return 'This email has not been found as a Pro purchase.';
  if (r.paid) return 'Payment found — check your inbox and click the verification link.';
  if (r.error) return `Error: ${r.error}`;
  return 'Not verified yet.';
});
</script>

<style scoped>
.pro-steps {
  margin: 0;
  padding-left: 20px;
  line-height: 1.6;
}

.pro-steps li {
  margin-bottom: 2px;
}
</style>
