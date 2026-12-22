import { describe, it, expect, beforeEach, vi } from 'vitest';

const { invokeMock, listenHandlers } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  listenHandlers: new Map<string, (event: { payload: unknown }) => void>(),
}));

vi.mock('@/services/invoke', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
  listen: vi.fn(async (event: string, handler: (e: { payload: unknown }) => void) => {
    listenHandlers.set(event, handler);
    return () => {
      listenHandlers.delete(event);
    };
  }),
}));

vi.mock('@/services/tauri', () => ({
  generatePairingCodes: vi.fn(async () => ({ uuid: 'u', passphrase: ['a', 'b', 'c'] })),
  hashPairingCode: vi.fn(async (v: string) => `hash:${v}`),
  startWebrtcSession: vi.fn(async () => undefined),
  startLanHost: vi.fn(async () => ({ ip: '192.168.1.2', port: 34801 })),
  stopWebrtcSession: vi.fn(async () => undefined),
  requestStartSync: vi.fn(async () => undefined),
}));

vi.mock('@/services/signalling', () => ({
  getConfiguredSignalingUrl: vi.fn(async () => 'wss://relay.example/ws'),
}));

vi.mock('vue-i18n', () => ({
  useI18n: () => ({ t: (key: string) => key }),
}));

import { useConnect } from '@/composables/useConnect';

describe('useConnect', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    listenHandlers.clear();
  });

  it('tracks connected peers and clears them on disconnect event', async () => {
    const c = useConnect();
    await c.startEventListeners();

    listenHandlers.get('peer-connected')?.({
      payload: {
        device_id: 'dev-1',
        name: 'Pixel',
        ip: '',
        port: 0,
        device_type: '',
        os: 'android',
        models_enabled: [],
        protocol_version: 2,
        storage_used: 0,
        storage_capacity: 0,
        last_seen: '',
        photo_count: 0,
        video_count: 0,
        remote_photo_count: 0,
        remote_video_count: 0,
      },
    });

    expect(c.peerList.value).toHaveLength(1);
    expect(c.peerList.value[0].name).toBe('Pixel');
    expect(c.isConnected.value).toBe(true);

    listenHandlers.get('peer-disconnected')?.({ payload: 'dev-1' });
    expect(c.peerList.value).toHaveLength(0);
    expect(c.isConnected.value).toBe(false);
  });

  it('join uses selected LAN host over configured relay', async () => {
    const tauri = await import('@/services/tauri');
    const c = useConnect();
    c.selectLanHost({ name: 'Desk', ip: '192.168.1.45', port: 34801, room_id: '' });
    c.joinPassphrase.value = 'alpha beta gamma';

    await c.joinWebRTC();

    expect(tauri.hashPairingCode).toHaveBeenCalledWith('alpha beta gamma');
    expect(tauri.startWebrtcSession).toHaveBeenCalledWith(
      'hash:alpha beta gamma',
      true,
      'ws://192.168.1.45:34801',
    );
  });

  it('shows connection errors and clears loading state', async () => {
    const tauri = await import('@/services/tauri');
    vi.mocked(tauri.startWebrtcSession).mockRejectedValueOnce(new Error('boom'));

    const c = useConnect();
    c.joinPassphrase.value = 'words';
    await c.joinWebRTC('192.168.1.9', '34801');

    expect(c.loading.value).toBe(false);
    // t() returns the key in tests; the error is interpolated into the key.
    expect(c.connectionStatus.value).toBe('connect.error_joining');
  });
});
