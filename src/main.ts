import { createApp } from 'vue';
import { createPinia } from 'pinia';
import piniaPluginPersistedstate from 'pinia-plugin-persistedstate';
import App from './App.vue';
import 'vuetify/styles';
import '@mdi/font/css/materialdesignicons.css';

// Import only the Vuetify components actually used in src/ (57 tags, see
// grep '<v-' over src/**/*.vue). Importing `* as components` pulls every
// Vuetify component — including VDataTable, VDatePicker, VCalendar, … —
// into the initial bundle. If you use a new `v-*` tag, add its component
// here or it will not render.
import {
  VAlert,
  VApp,
  VAppBar,
  VAvatar,
  VBottomSheet,
  VBtn,
  VBtnToggle,
  VCard,
  VCardActions,
  VCardItem,
  VCardSubtitle,
  VCardText,
  VCardTitle,
  VCheckbox,
  VChip,
  VCol,
  VCombobox,
  VContainer,
  VDialog,
  VDivider,
  VExpandTransition,
  VExpansionPanel,
  VExpansionPanelText,
  VExpansionPanelTitle,
  VExpansionPanels,
  VFadeTransition,
  VIcon,
  VImg,
  VLayout,
  VList,
  VListItem,
  VListItemSubtitle,
  VListItemTitle,
  VMain,
  VMenu,
  VNavigationDrawer,
  VOverlay,
  VProgressCircular,
  VProgressLinear,
  VRadio,
  VRadioGroup,
  VRow,
  VSelect,
  VSheet,
  VSlideYReverseTransition,
  VSlider,
  VSnackbar,
  VSpacer,
  VSwitch,
  VTab,
  VTabs,
  VTextField,
  VToolbar,
  VToolbarTitle,
  VTooltip,
  VWindow,
  VWindowItem,
} from 'vuetify/components';
import { createVuetify } from 'vuetify/dist/vuetify.js';
import { createI18n } from 'vue-i18n';
import en from './locales/en.json';

import './styles/animations.css';
import './styles/tokens.css';

// Desktop runs on Tauri 3 with an embedded Chromium (CEF) runtime, which
// composites CSS animations fine; mobile runs on a system WebView (WebKit),
// where infinite animations freeze the UI. `animations.css` keeps its
// WebKit freezes off on CEF via this class — see that file.
if (typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window)) {
  document.documentElement.classList.add('siegu-cef');
}

import { getThemePreference, initSystemTheme, resolveTheme, syncTheme } from './services/theme';
import { videoCodecSupport } from './utils/mediaCapabilities';
import { cleanupAllEventListeners } from './services/events';
import { startMemorySampler } from './composables/useUiPerf';

const savedLang: string = localStorage.getItem('siegu_language') || 'en';

// Only the active locale is loaded at boot; every other locale is a separate
// chunk fetched on demand. Language changes reload the page (see
// `setLanguage` in the settings store), so the newly active locale is loaded
// by this same code path on the next boot. English is always bundled as the
// fallback locale.
const localeLoaders: Record<string, () => Promise<{ default: typeof en }>> = {
  nl: () => import('./locales/nl.json'),
  fr: () => import('./locales/fr.json'),
  es: () => import('./locales/es.json'),
  pap: () => import('./locales/pap.json'),
  de: () => import('./locales/de.json'),
  it: () => import('./locales/it.json'),
  pt: () => import('./locales/pt.json'),
};

const messages: Record<string, typeof en> = { en };
const loadLocale = localeLoaders[savedLang];
if (loadLocale) {
  try {
    messages[savedLang] = (await loadLocale()).default;
  } catch {
    // Fall back to English; a missing locale file must not break boot.
  }
}

const i18n = createI18n({
  legacy: false,
  locale: savedLang,
  fallbackLocale: 'en',
  messages,
});

const vuetify = createVuetify({
  components: {
    VAlert,
    VApp,
    VAppBar,
    VAvatar,
    VBottomSheet,
    VBtn,
    VBtnToggle,
    VCard,
    VCardActions,
    VCardItem,
    VCardSubtitle,
    VCardText,
    VCardTitle,
    VCheckbox,
    VChip,
    VCol,
    VCombobox,
    VContainer,
    VDialog,
    VDivider,
    VExpandTransition,
    VExpansionPanel,
    VExpansionPanelText,
    VExpansionPanelTitle,
    VExpansionPanels,
    VFadeTransition,
    VIcon,
    VImg,
    VLayout,
    VList,
    VListItem,
    VListItemSubtitle,
    VListItemTitle,
    VMain,
    VMenu,
    VNavigationDrawer,
    VOverlay,
    VProgressCircular,
    VProgressLinear,
    VRadio,
    VRadioGroup,
    VRow,
    VSelect,
    VSheet,
    VSlideYReverseTransition,
    VSlider,
    VSnackbar,
    VSpacer,
    VSwitch,
    VTab,
    VTabs,
    VTextField,
    VToolbar,
    VToolbarTitle,
    VTooltip,
    VWindow,
    VWindowItem,
  },
  theme: {
    defaultTheme: resolveTheme(),
    themes: {
      light: {
        colors: {
          primary: '#000000',
          onPrimary: '#ffffff',
          background: '#fafafa',
          surface: '#ffffff',
          'surface-variant': '#f4f4f5',
          'on-surface': '#18181b',
          'on-surface-variant': '#52525b',
          error: '#ef4444',
          success: '#22c55e',
          info: '#000000',
          warning: '#f59e0b',
        },
      },
      dark: {
        colors: {
          primary: '#ffffff',
          onPrimary: '#000000',
          background: '#09090b',
          surface: '#18181b',
          'surface-variant': '#27272a',
          'on-surface': '#fafafa',
          'on-surface-variant': '#a1a1aa',
          error: '#f87171',
          success: '#4ade80',
          info: '#ffffff',
          warning: '#fbbf24',
        },
      },
    },
  },
});

function syncThemeLocal(): void {
  syncTheme((resolved) => {
    vuetify.theme.global.name.value = resolved;
  });
}

syncThemeLocal();

window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
  if (getThemePreference() === 'system') {
    syncThemeLocal();
  }
});

void initSystemTheme((resolved) => {
  vuetify.theme.global.name.value = resolved;
});

const pinia = createPinia();
pinia.use(piniaPluginPersistedstate);

// Chromium builds without proprietary codecs (the CEF runtime shipped with the
// desktop app) reject H.264/AAC outright. Log the probe so a "video failed"
// report can be distinguished from a broken file at a glance.
console.info('[media] codec support:', JSON.stringify(videoCodecSupport()));

createApp(App).use(pinia).use(vuetify).use(i18n).mount('#app');

// Sample JS heap every 30s to detect memory growth over time
// (the "snap after minutes" leak). Open chrome://inspect on desktop to
// view the timeline, or read samples via getMemorySamples() from the console.
startMemorySampler();

window.addEventListener('error', (event) => {
  console.error('[Siegu] Unhandled error:', event.error);
});

window.addEventListener('unhandledrejection', (event) => {
  console.error('[Siegu] Unhandled rejection:', event.reason);
});

// When the tab/window is hidden (user switches apps on mobile), clean up
// Tauri event listeners so high-frequency events like `analysis-activity`
// during indexing don't keep firing and accumulating state while the app is
// in the background. Listeners are re-subscribed when the tab becomes visible
// again because Pinia stores are lazy-initialized on first access.
let wasVisible = document.visibilityState === 'visible';
document.addEventListener('visibilitychange', () => {
  const nowVisible = document.visibilityState === 'visible';
  if (wasVisible && !nowVisible) {
    cleanupAllEventListeners();
  }
  wasVisible = nowVisible;
});
