import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import ProUpsell from '@/components/shared/ProUpsell.vue';
import ProSection from '@/components/settings/ProSection.vue';
import { APP_PRO_URL } from '@/services/appConfig';

const tMock = { $t: (msg: string) => msg };

function mountUpsell(props: { compact?: boolean } = {}) {
  return mount(ProUpsell, {
    props,
    global: {
      mocks: tMock,
      stubs: {
        'v-icon': true,
        'v-avatar': true,
        // Render the CTA as a real anchor so its href is assertable.
        'v-btn': { template: '<a :href="$attrs.href"><slot /></a>' },
      },
    },
  });
}

function mountProSection(props: { isPro: boolean }) {
  return mount(ProSection, {
    props: {
      email: '',
      sending: false,
      verifying: false,
      saving: false,
      result: null,
      licenseUrl: '',
      proUrl: APP_PRO_URL,
      signallingUrl: '',
      signallingToken: '',
      signallingTesting: false,
      signallingSaving: false,
      signalPingResult: null,
      turnEnabled: false,
      turnPort: '',
      turnPublicHost: '',
      turnSaving: false,
      verifyDialog: false,
      verifyDialogSending: false,
      verifyDialogVerifying: false,
      ...props,
    },
    global: {
      mocks: tMock,
      // Auto-stubs render no slot content by default, which would hide the
      // verify button label and the Pro-state alert text that the real
      // Vuetify components render. Render default slots so the assertions
      // observe what the user would see.
      renderStubDefaultSlot: true,
      stubs: {
        'v-icon': true,
        'v-btn': true,
        'v-avatar': true,
        'v-text-field': true,
        'v-alert': true,
        'v-dialog': true,
        'v-divider': true,
        'v-switch': true,
        'v-expand-transition': true,
        ProUpsell: { template: '<div class="stub-pro-upsell" />' },
      },
    },
  });
}

describe('ProUpsell', () => {
  it('shows what Pro unlocks, the price and one tap to the Pro page', () => {
    const wrapper = mountUpsell();

    expect(wrapper.text()).toContain('pro.upsell_title');
    expect(wrapper.text()).toContain('pro.upsell_desc');
    expect(wrapper.text()).toContain('pro.benefit_internet');
    expect(wrapper.text()).toContain('pro.benefit_relay');
    expect(wrapper.text()).toContain('pro.benefit_early');
    expect(wrapper.text()).toContain('pro.benefit_support');
    expect(wrapper.text()).toContain('pro.price');
    expect(wrapper.text()).toContain('pro.cta');
    // Never a hardcoded Stripe URL: the CTA goes to the landing pricing page.
    expect(wrapper.find('a').attributes('href')).toBe(APP_PRO_URL);
    expect(wrapper.html()).not.toContain('stripe');
    // No Family tier sold in the app.
    expect(wrapper.text().toLowerCase()).not.toContain('family');
  });

  it('compact hides the benefit list but keeps price and CTA', () => {
    const wrapper = mountUpsell({ compact: true });

    expect(wrapper.text()).toContain('pro.upsell_title');
    expect(wrapper.text()).toContain('pro.price');
    expect(wrapper.text()).toContain('pro.cta');
    expect(wrapper.text()).not.toContain('pro.benefit_internet');
    expect(wrapper.find('a').attributes('href')).toBe(APP_PRO_URL);
  });
});

describe('ProSection', () => {
  it('shows the upsell and the how-to-unlock steps when not Pro', () => {
    const wrapper = mountProSection({ isPro: false });

    expect(wrapper.find('.stub-pro-upsell').exists()).toBe(true);
    expect(wrapper.text()).toContain('settings.pro_how_title');
    expect(wrapper.text()).toContain('settings.pro_how_step1');
    expect(wrapper.text()).toContain('settings.pro_how_step2');
    expect(wrapper.text()).toContain('settings.pro_how_step3');
    // The verify form is visible: email field + Verify Pro button.
    expect(wrapper.html()).toContain('v-text-field');
    expect(wrapper.text()).toContain('settings.pro_verify');
    expect(wrapper.text()).not.toContain('pro.active_title');
  });

  it('shows the Pro state and hides the upsell and verify form when Pro', () => {
    const wrapper = mountProSection({ isPro: true });

    expect(wrapper.find('.stub-pro-upsell').exists()).toBe(false);
    expect(wrapper.text()).toContain('pro.active_title');
    expect(wrapper.text()).toContain('pro.active_desc');
    expect(wrapper.text()).not.toContain('settings.pro_how_title');
    expect(wrapper.text()).not.toContain('settings.pro_verify');
    expect(wrapper.html()).not.toContain('v-text-field');
  });
});
