/**
 * Codec capability probes for the running webview.
 *
 * The desktop app embeds a CEF build without proprietary codecs, so H.264/AAC
 * MP4s return an empty `canPlayType` and must be transcoded by the media server
 * (`/video`) instead of streamed directly (`/media`). Keeping the probe in one
 * place lets the UI suppress hover previews that would otherwise fail and lets
 * startup logging report exactly what the renderer supports.
 */
const VIDEO_EXTENSIONS = new Set(['mp4', 'mov', 'm4v']);

let probe: HTMLVideoElement | null = null;

function canPlay(type: string): boolean {
  if (typeof document === 'undefined') return true;
  probe ??= document.createElement('video');
  return probe.canPlayType(type) !== '';
}

export function supportsH264(): boolean {
  return canPlay('video/mp4; codecs="avc1.42E01E"');
}

export function supportsHevc(): boolean {
  return canPlay('video/mp4; codecs="hvc1.1.6.L93.B0"');
}

export function supportsVp8(): boolean {
  return canPlay('video/webm; codecs="vp8"');
}

export function supportsVp9(): boolean {
  return canPlay('video/webm; codecs="vp9"');
}

export function supportsOpus(): boolean {
  return canPlay('audio/webm; codecs="opus"');
}

/** Whether the original file can be rendered without transcoding. */
export function canPlayVideoFile(location: string | undefined | null): boolean {
  if (!location) return false;
  const ext = location.split('.').pop()?.toLowerCase() ?? '';
  if (VIDEO_EXTENSIONS.has(ext)) return supportsH264();
  if (ext === 'webm') return supportsVp9() || supportsVp8();
  // Unknown container: optimistically let the element try.
  return true;
}

/** Snapshot used by the startup console message. */
export function videoCodecSupport(): Record<string, string> {
  const probeEl = typeof document !== 'undefined' ? document.createElement('video') : null;
  const check = (type: string): string => probeEl?.canPlayType(type) ?? 'probably';
  return {
    h264: check('video/mp4; codecs="avc1.42E01E"'),
    hevc: check('video/mp4; codecs="hvc1.1.6.L93.B0"'),
    vp8: check('video/webm; codecs="vp8"'),
    vp9: check('video/webm; codecs="vp9"'),
    opus: check('audio/webm; codecs="opus"'),
  };
}
