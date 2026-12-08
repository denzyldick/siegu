<script setup lang="ts">
import { APP_PRO_URL } from '@/services/appConfig';

// The single in-app Pro upsell, used everywhere the outside-LAN limit comes
// up (ConnectView network confirm, Settings → Pro). One component keeps the
// value, the price and the destination identical in every spot.
//
// - The CTA goes to APP_PRO_URL (the landing page's #pricing section) — never
//   a hardcoded Stripe URL; the landing page owns checkout.
// - No Family tier here: Family is waitlist-only and is not sold in the app.
// - No tracking: the link is a plain href, nothing is measured.
withDefaults(
  defineProps<{
    // Compact: title + one-line pitch + price + CTA, no benefit list.
    // For tight spots like the ConnectView confirm dialog.
    compact?: boolean;
  }>(),
  {
    compact: false,
  },
);

const benefits = [
  { icon: 'mdi-earth', key: 'pro.benefit_internet' },
  { icon: 'mdi-server-network-outline', key: 'pro.benefit_relay' },
  { icon: 'mdi-sparkles-outline', key: 'pro.benefit_early' },
  { icon: 'mdi-face-agent', key: 'pro.benefit_support' },
];
</script>

<template>
  <v-card variant="flat" color="surface" rounded="xl" class="border overflow-hidden">
    <v-card-text class="pa-4">
      <div class="d-flex align-center mb-2">
        <v-avatar color="rgb(var(--v-theme-surface-light))" size="32" class="mr-3">
          <v-icon color="rgb(var(--v-theme-on-surface))" size="small">mdi-crown-outline</v-icon>
        </v-avatar>
        <div class="text-subtitle-1 font-weight-bold text-high-emphasis">
          {{ $t('pro.upsell_title') }}
        </div>
      </div>

      <p class="text-body-2 text-medium-emphasis mb-3" style="line-height: 1.5">
        {{ $t('pro.upsell_desc') }}
      </p>

      <ul v-if="!compact" class="pro-benefits mb-3">
        <li v-for="benefit in benefits" :key="benefit.key">
          <v-icon size="16" color="success" class="mr-2">mdi-check</v-icon>
          <span class="text-body-2 text-high-emphasis">{{ $t(benefit.key) }}</span>
        </li>
      </ul>

      <div class="d-flex align-center justify-space-between flex-wrap ga-2">
        <span class="text-body-2 font-weight-bold text-high-emphasis">{{ $t('pro.price') }}</span>
        <v-btn
          size="small"
          variant="flat"
          color="primary"
          class="px-4 siegu-btn"
          :href="APP_PRO_URL"
          target="_blank"
          rel="noopener"
        >
          {{ $t('pro.cta') }}
          <v-icon end size="14">mdi-open-in-new</v-icon>
        </v-btn>
      </div>
    </v-card-text>
  </v-card>
</template>

<style scoped>
.pro-benefits {
  list-style: none;
  margin: 0;
  padding: 0;
}

.pro-benefits li {
  display: flex;
  align-items: center;
  padding: 4px 0;
}
</style>
