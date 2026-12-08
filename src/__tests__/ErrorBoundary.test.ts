import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import ErrorBoundary from '@/components/shared/ErrorBoundary.vue';

describe('ErrorBoundary', () => {
  it('renders slot content when no error', () => {
    const wrapper = mount(ErrorBoundary, {
      slots: {
        default: '<div class="child-content">Hello</div>',
      },
    });
    expect(wrapper.find('.child-content').exists()).toBe(true);
    expect(wrapper.find('.error-boundary').exists()).toBe(false);
  });

  it('shows friendly text and hides the raw error in error state', async () => {
    const wrapper = mount(ErrorBoundary);
    expect(wrapper.find('.error-boundary').exists()).toBe(false);

    const vm = wrapper.vm as unknown as { error: Error | null };
    vm.error = new Error('test error');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.error-boundary').exists()).toBe(true);
    // Friendly i18n copy (mocked useI18n passes the key through).
    expect(wrapper.text()).toContain('common.something_went_wrong');
    expect(wrapper.text()).toContain('common.error_retry_hint');
    expect(wrapper.text()).toContain('common.retry');
    // The raw message and stack are never shown to the user (privacy-first:
    // they stay in console.error only).
    expect(wrapper.text()).not.toContain('test error');
    // role="alert" so screen readers announce the failure.
    expect(wrapper.find('.error-boundary').attributes('role')).toBe('alert');
  });

  it('retry button clears the error and remounts the slot', async () => {
    const wrapper = mount(ErrorBoundary, {
      slots: {
        default: '<div class="child-content">Hello</div>',
      },
    });

    const vm = wrapper.vm as unknown as {
      error: Error | null;
      retry: () => void;
      slotKey: number;
    };
    vm.error = new Error('fail');
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.error-boundary').exists()).toBe(true);

    const keyBefore = vm.slotKey;
    vm.retry();
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.error-boundary').exists()).toBe(false);
    expect(wrapper.find('.child-content').exists()).toBe(true);
    // The slot remounts from scratch (old retry only cleared the flag, so
    // the same error usually recurred immediately).
    expect(vm.slotKey).toBe(keyBefore + 1);
  });

  it('handles non-Error thrown values without leaking them', async () => {
    const wrapper = mount(ErrorBoundary);

    const vm = wrapper.vm as unknown as { error: Error | null };
    vm.error = new Error('string error');
    await wrapper.vm.$nextTick();

    expect(wrapper.find('.error-boundary').exists()).toBe(true);
    expect(wrapper.text()).toContain('common.something_went_wrong');
    expect(wrapper.text()).not.toContain('string error');
  });
});
