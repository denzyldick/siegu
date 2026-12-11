import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import ProUpsell from '@/components/shared/ProUpsell.vue';
import ProSection from '@/components/settings/ProSection.vue';
import { APP_PRO_URL } from '@/services/appConfig';

const tMock = { $t: (msg: string) => msg };

function mountUpsell(
  props: { compact?: boolean; trialAvailable?: boolean; trialEnded?: boolean } = {},
) {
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

function mountProSection(props: {
  isPro: boolean;
  trialActive?: boolean;
  trialDaysLeft?: number;
  trialEnded?: boolean;
  trialAvailable?: boolean;
  trialReminderDue?: boolean;
}) {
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
      trialActive: false,
      trialDaysLeft: 0,
      trialEnded: false,
      trialAvailable: true,
      trialReminderDue: false,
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

  it('offers the 14-day trial as the primary button while a trial is available', async () => {
    const wrapper = mountUpsell({ trialAvailable: true });

    const trialButton = wrapper.find('[data-test="pro-trial-start"]');
    expect(trialButton.exists()).toBe(true);
    expect(trialButton.text()).toContain('pro.trial_cta');
    // Get Pro stays as the secondary option; the trial is the primary one.
    expect(wrapper.text()).toContain('pro.cta');

    await trialButton.trigger('click');
    expect(wrapper.emitted('start-trial')).toHaveLength(1);
  });

  it('shows the ended copy and no trial button after a trial has ended', () => {
    const wrapper = mountUpsell({ trialEnded: true });

    expect(wrapper.text()).toContain('pro.trial_ended_title');
    expect(wrapper.text()).toContain('pro.trial_ended_desc');
    expect(wrapper.find('[data-test="pro-trial-start"]').exists()).toBe(false);
    expect(wrapper.text()).toContain('pro.cta');
  });

  it('shows no trial button when no trial is available and none has ended', () => {
    const wrapper = mountUpsell();

    expect(wrapper.find('[data-test="pro-trial-start"]').exists()).toBe(false);
    expect(wrapper.text()).toContain('pro.cta');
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

  it('shows the trial banner and hides the upsell while a trial runs', () => {
    const wrapper = mountProSection({ isPro: false, trialActive: true, trialDaysLeft: 3 });

    expect(wrapper.find('[data-test="pro-trial-banner"]').exists()).toBe(true);
    expect(wrapper.text()).toContain('pro.trial_banner');
    expect(wrapper.find('.stub-pro-upsell').exists()).toBe(false);
    // The buy flow stays visible so they can buy during the trial.
    expect(wrapper.text()).toContain('settings.pro_how_title');
    expect(wrapper.text()).toContain('settings.pro_verify');
  });

  it('uses the singular banner copy on the last trial day', () => {
    const wrapper = mountProSection({ isPro: false, trialActive: true, trialDaysLeft: 1 });

    // The $t mock returns the key itself, so the banner title is exactly
    // the singular key, not the plural one with {days} filled in.
    const banner = wrapper.find('[data-test="pro-trial-banner"]');
    expect(banner.find('.text-body-2').text()).toBe('pro.trial_banner_one');
  });

  it('shows the one day-10 reminder while a trial runs', () => {
    const wrapper = mountProSection({
      isPro: false,
      trialActive: true,
      trialDaysLeft: 4,
      trialReminderDue: true,
    });

    expect(wrapper.find('[data-test="pro-trial-reminder"]').exists()).toBe(true);
    expect(wrapper.text()).toContain('pro.trial_reminder');
  });

  it('shows the upsell again after a trial has ended', () => {
    const wrapper = mountProSection({
      isPro: false,
      trialActive: false,
      trialEnded: true,
      trialAvailable: false,
    });

    expect(wrapper.find('.stub-pro-upsell').exists()).toBe(true);
    expect(wrapper.find('[data-test="pro-trial-banner"]').exists()).toBe(false);
  });
});
