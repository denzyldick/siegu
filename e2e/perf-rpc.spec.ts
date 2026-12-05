import { test, expect, type Page } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
import { getWebToken, rpc } from './helpers';

/**
 * Performance + RPC-coverage test for the Vue (web-host) UI.
 *
 * Goals:
 * - exercise real UI flows (including the reported "search dubai -> click
 *   location" path) and record main-thread long tasks / frame jank.
 * - record every /rpc call (name, duration, bytes, status) seen during the run.
 * - directly benchmark safe read RPC commands so the Rust backend surface is
 *   covered without mutating real data.
 *
 * Run against a running web host (default playwright config) or:
 *   E2E_WEB_PORT=8877 bunx playwright test e2e/perf-rpc.spec.ts --project=chromium
 */

type RpcCall = {
  name: string;
  status: number;
  durationMs: number;
  respBytes: number;
  error?: string;
  source: 'ui' | 'direct';
};

type Interaction = {
  label: string;
  durationMs: number;
  actionError: string | null;
  longTaskCount: number;
  longTaskMaxMs: number;
  longTaskTotalMs: number;
  slowFramesGt50ms: number;
  frozenFramesGt200ms: number;
  maxFrameMs: number;
  rpcNames: string[];
};

const DANGEROUS = new Set([
  'add_directory',
  'remove_directory',
  'remove_directory_full',
  'delete_photo_permanently',
  'cleanup_database',
  'analyze_photo',
  'analyze_photo_model',
  'analyze_model',
  'download_models',
  'abort_indexing',
  'pause_indexing',
  'resume_indexing',
  'index_faces',
  'reload_models',
  'unload_models',
  'set_wallpaper',
  'fetch_original',
  'start_duplicate_scan',
  'initialize_sync_folder',
  'request_start_sync',
  'enter_view_only',
  'remove_device',
  'rename_device',
  'clear_logs',
]);

// Safe read commands to benchmark directly (covers RPC->Rust backend surface).
const SAFE_READ_COMMANDS: Array<{ name: string; payload: Record<string, unknown> }> = [
  { name: 'is_initialized', payload: {} },
  { name: 'get_config', payload: {} },
  { name: 'list_directories', payload: {} },
  { name: 'get_unindexed_count', payload: {} },
  { name: 'get_max_photo_rowid', payload: {} },
  { name: 'get_last_scan_time', payload: {} },
  { name: 'get_indexing_status', payload: {} },
  { name: 'check_models', payload: {} },
  { name: 'get_model_capabilities', payload: {} },
  { name: 'search_facets', payload: {} },
  { name: 'get_search_facets', payload: {} },
  { name: 'day_counts', payload: { from: '2000-01-01', to: '2030-12-31' } },
  { name: 'get_heatmap_data', payload: {} },
  { name: 'list_objects', payload: {} },
  { name: 'get_top_tags', payload: { limit: 50 } },
  { name: 'get_location_names', payload: {} },
  { name: 'get_people', payload: {} },
  { name: 'get_unnamed_faces', payload: {} },
  { name: 'list_albums', payload: {} },
  { name: 'get_album_sections', payload: {} },
  { name: 'count_trash', payload: {} },
  { name: 'list_trash', payload: { limit: 100 } },
  { name: 'find_stories', payload: { limit: 10 } },
  { name: 'get_model_timing_averages', payload: {} },
  { name: 'get_storage_usage', payload: {} },
];

function round(n: number): number {
  return Math.round(n * 100) / 100;
}
function pct(arr: number[], p: number): number {
  if (!arr.length) return 0;
  const s = [...arr].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor((p / 100) * s.length))];
}

async function installPerfObservers(page: Page): Promise<void> {
  await page.addInitScript(() => {
    (window as any).__perf = { longTasks: [] as Array<{ duration: number; start: number; name: string }> };
    try {
      new PerformanceObserver((list) => {
        for (const e of list.getEntries()) {
          (window as any).__perf.longTasks.push({ duration: e.duration, start: e.startTime, name: e.name });
        }
      }).observe({ entryTypes: ['longtask'] });
    } catch {
      // longtask not supported
    }
    (window as any).__perfFrameSample = (ms: number) =>
      new Promise<number[]>((resolve) => {
        const frames: number[] = [];
        let last = performance.now();
        const end = last + ms;
        function step(now: number) {
          frames.push(now - last);
          last = now;
          if (now < end) requestAnimationFrame(step);
          else resolve(frames);
        }
        requestAnimationFrame(step);
      });
  });
}

function attachRpcRecorder(page: Page, sink: RpcCall[], source: 'ui' | 'direct' = 'ui'): void {
  page.on('request', (req) => {
    if (req.url().includes('/rpc')) (req as any).__t0 = Date.now();
  });
  page.on('requestfinished', async (req) => {
    if (!req.url().includes('/rpc')) return;
    let name = '?';
    try {
      name = (req.postDataJSON() as any)?.name || '?';
    } catch {
      /* ignore */
    }
    let respBytes = 0;
    let status = 0;
    try {
      const r = await req.response();
      status = r?.status() || 0;
      const b = await r?.body();
      respBytes = b?.length || 0;
    } catch {
      /* ignore */
    }
    sink.push({ name, status, durationMs: Date.now() - ((req as any).__t0 || Date.now()), respBytes, source });
  });
  page.on('requestfailed', async (req) => {
    if (!req.url().includes('/rpc')) return;
    let name = '?';
    try {
      name = (req.postDataJSON() as any)?.name || '?';
    } catch {
      /* ignore */
    }
    sink.push({
      name,
      status: 0,
      durationMs: Date.now() - ((req as any).__t0 || Date.now()),
      respBytes: 0,
      error: req.failure()?.errorText,
      source,
    });
  });
}

async function measureInteraction(
  page: Page,
  sink: RpcCall[],
  label: string,
  action: () => Promise<void>,
  settleMs = 1500,
): Promise<Interaction> {
  const start = Date.now();
  let before = 0;
  try {
    before = await page.evaluate(() => (window as any).__perf.longTasks.length);
  } catch {
    /* ignore */
  }
  const beforeRpc = sink.length;
  const framePromise = page
    .evaluate((ms) => (window as any).__perfFrameSample(ms), Math.max(settleMs, 1000))
    .catch(() => [] as number[]);
  let actionError: string | null = null;
  try {
    await action();
  } catch (e) {
    actionError = String(e).slice(0, 400);
  }
  await page.waitForTimeout(settleMs);
  const frames = await framePromise;
  let longTasks: Array<{ duration: number }> = [];
  try {
    longTasks = await page.evaluate((n) => (window as any).__perf.longTasks.slice(n), before);
  } catch (e) {
    actionError = (actionError ? actionError + ' | ' : '') + `longtask-read:${String(e).slice(0, 120)}`;
  }
  const rpcs = sink.slice(beforeRpc);
  return {
    label,
    durationMs: Date.now() - start,
    actionError,
    longTaskCount: longTasks.length,
    longTaskMaxMs: round(Math.max(0, ...longTasks.map((t) => t.duration))),
    longTaskTotalMs: round(longTasks.reduce((a, b) => a + b.duration, 0)),
    slowFramesGt50ms: frames.filter((d) => d > 50).length,
    frozenFramesGt200ms: frames.filter((d) => d > 200).length,
    maxFrameMs: round(Math.max(0, ...frames)),
    rpcNames: rpcs.map((r) => r.name),
  };
}

async function clickIfVisible(page: Page, locator: ReturnType<Page['locator']>): Promise<boolean> {
  const n = await locator.count().catch(() => 0);
  if (n > 0 && (await locator.first().isVisible().catch(() => false))) {
    await locator.first().click({ timeout: 5000 });
    return true;
  }
  return false;
}

test.describe('Perf & RPC coverage (Vue web host)', () => {
  test.describe.configure({ mode: 'serial' });
  test.setTimeout(180_000);

  test('UI flows + RPC benchmark produce a hotspot report', async ({ page }) => {
    const rpcCalls: RpcCall[] = [];
    const interactions: Interaction[] = [];
    attachRpcRecorder(page, rpcCalls, 'ui');
    await installPerfObservers(page);

    await page.goto('/');
    await expect(page.locator('.media-card-container').first()).toBeVisible({ timeout: 30_000 });
    await page.waitForTimeout(2000);

    const push = (i: Interaction) => interactions.push(i);

    push(await measureInteraction(page, rpcCalls, 'initial_settle', async () => {}, 1000));

    push(
      await measureInteraction(
        page,
        rpcCalls,
        'scroll_gallery',
        async () => {
          for (let i = 0; i < 6; i++) {
            await page.mouse.wheel(0, 1400);
            await page.waitForTimeout(250);
          }
        },
        1500,
      ),
    );
    await page.evaluate(() => window.scrollTo(0, 0)).catch(() => {});

    // --- reported freeze: search "dubai" then click a location facet ---
    push(await measureInteraction(page, rpcCalls, 'open_search_dropdown', async () => {
      await page.locator('.search-field').click({ timeout: 5000 });
    }, 1200));

    push(await measureInteraction(page, rpcCalls, 'type_search_dubai', async () => {
      await page.locator('.search-input').fill('dubai');
    }, 2500));

    push(await measureInteraction(page, rpcCalls, 'click_location_dubai', async () => {
      // Prefer a location card (facet) containing Dubai; fallback to any Dubai text.
      const loc = page.locator('.place-card', { hasText: /dubai/i }).first();
      if ((await loc.count()) > 0) await loc.click({ timeout: 5000 });
      else await page.locator('.search-dropdown >> text=/dubai/i').first().click({ timeout: 5000 });
    }, 4000));

    const afterDubai = {
      tiles: await page.locator('.media-card-container').count().catch(() => -1),
      searchValue: await page.locator('.search-input').inputValue().catch(() => ''),
      url: page.url(),
    };

    push(await measureInteraction(page, rpcCalls, 'scroll_after_dubai_filter', async () => {
      for (let i = 0; i < 4; i++) {
        await page.mouse.wheel(0, 1200);
        await page.waitForTimeout(250);
      }
    }, 1200));

    // Clear active location filter if applied.
    push(await measureInteraction(page, rpcCalls, 'clear_location_filter', async () => {
      const active = page.locator('.place-card.facet-active').first();
      if ((await active.count()) > 0) await active.click({ timeout: 3000 });
    }, 1500));

    // Magic/filter cards
    push(await measureInteraction(page, rpcCalls, 'open_dropdown_for_filters', async () => {
      await page.locator('.search-field').click({ timeout: 5000 });
    }, 1000));
    push(await measureInteraction(page, rpcCalls, 'click_faces_filter', async () => {
      await clickIfVisible(page, page.getByText('Faces', { exact: true }).first());
    }, 2000));
    push(await measureInteraction(page, rpcCalls, 'click_videos_filter', async () => {
      await page.locator('.search-field').click({ timeout: 5000 }).catch(() => {});
      await page.waitForTimeout(300);
      await clickIfVisible(page, page.getByText('Videos', { exact: true }).first());
    }, 2000));

    // Collections / people / albums path (exercises get_album_sections, get_people, get_unnamed_faces, list_albums)
    push(await measureInteraction(page, rpcCalls, 'open_collections', async () => {
      await clickIfVisible(page, page.locator('button[data-tour="dock-collections"]'));
    }, 3000));
    push(await measureInteraction(page, rpcCalls, 'scroll_collections', async () => {
      for (let i = 0; i < 3; i++) { await page.mouse.wheel(0, 1000); await page.waitForTimeout(250); }
    }, 1000));

    // Other pages that trigger backend reads
    push(await measureInteraction(page, rpcCalls, 'open_settings', async () => {
      await clickIfVisible(page, page.locator('button[data-tour="dock-settings"], nav >> text=Settings').first());
    }, 2000));
    push(await measureInteraction(page, rpcCalls, 'open_duplicates', async () => {
      await clickIfVisible(page, page.locator('button[data-tour="dock-duplicates"], nav >> text=Duplicates').first());
    }, 2000));
    push(await measureInteraction(page, rpcCalls, 'open_map', async () => {
      await clickIfVisible(page, page.locator('button[data-tour="dock-map"], nav >> text=Map').first());
    }, 2000));
    push(await measureInteraction(page, rpcCalls, 'back_home', async () => {
      await clickIfVisible(page, page.locator('button[data-tour="dock-library"], nav >> text=Library').first());
    }, 2000));

    // --- Direct RPC benchmark / coverage (safe read commands) ---
    const direct: RpcCall[] = [];
    const directErrors: Array<{ name: string; error: string }> = [];
    // ensure token/session is available
    await getWebToken(page);

    for (const cmd of SAFE_READ_COMMANDS) {
      const t0 = Date.now();
      try {
        const res = await rpc(page, cmd.name, cmd.payload);
        const body = JSON.stringify(res ?? {});
        direct.push({ name: cmd.name, status: res?.ok ? 200 : 500, durationMs: Date.now() - t0, respBytes: Buffer.byteLength(body), source: 'direct', error: res?.ok ? undefined : String((res as any)?.error || 'not-ok') });
      } catch (e) {
        const msg = String(e).slice(0, 300);
        direct.push({ name: cmd.name, status: 0, durationMs: Date.now() - t0, respBytes: 0, source: 'direct', error: msg });
        directErrors.push({ name: cmd.name, error: msg });
      }
    }

    // Exercise detail/batch RPCs using real IDs from the library.
    const listRes = await rpc<any>(page, 'list_files', { offset: 0, limit: 5, query: '', scan: false, favoritesOnly: false, videosOnly: false, personIds: null, personMatch: null, personAlone: false, location: null, tag: null, dateFrom: null, dateTo: null, hasFaces: false, aestheticsMin: null, camera: null, papers: false, nsfwOnly: false, storedOnly: false, notStoredOnly: false, random: false, orderBy: null, albumId: null });
    const photos = Array.isArray(listRes.result) ? listRes.result : (typeof listRes.result === 'string' ? JSON.parse(listRes.result) : []);
    const ids = (photos as any[]).map((p) => p.id).slice(0, 5);
    const detailCmds: Array<{ name: string; payload: Record<string, unknown> }> = [];
    if (ids.length) {
      detailCmds.push(
        { name: 'get_photo_by_id', payload: { id: ids[0] } },
        { name: 'get_photos_by_ids', payload: { ids } },
        { name: 'get_photo_encoded_batch', payload: { ids } },
        { name: 'get_photo_ocr', payload: { id: ids[0] } },
        { name: 'get_photo_transcript', payload: { id: ids[0] } },
        { name: 'get_faces_for_photo', payload: { photoId: ids[0] } },
      );
    }
    // person/album detail if present
    const peopleRes = await rpc<any>(page, 'get_people', {});
    const people = Array.isArray(peopleRes.result) ? peopleRes.result : (typeof peopleRes.result === 'string' ? JSON.parse(peopleRes.result) : []);
    if (people[0]?.id) {
      detailCmds.push({ name: 'get_person_photos', payload: { personId: people[0].id, offset: 0, limit: 50 } });
      detailCmds.push({ name: 'get_person_faces', payload: { personId: people[0].id } });
    }
    const albumsRes = await rpc<any>(page, 'list_albums', {});
    const albums = Array.isArray(albumsRes.result) ? albumsRes.result : (typeof albumsRes.result === 'string' ? JSON.parse(albumsRes.result) : []);
    if (albums[0]?.id) {
      detailCmds.push({ name: 'get_album', payload: { id: albums[0].id } });
      detailCmds.push({ name: 'get_album_contents', payload: { id: albums[0].id, offset: 0, limit: 50 } });
    }

    for (const cmd of detailCmds) {
      const t0 = Date.now();
      try {
        const res = await rpc(page, cmd.name, cmd.payload);
        const body = JSON.stringify(res ?? {});
        direct.push({ name: cmd.name, status: res?.ok ? 200 : 500, durationMs: Date.now() - t0, respBytes: Buffer.byteLength(body), source: 'direct', error: res?.ok ? undefined : String((res as any)?.error || 'not-ok') });
      } catch (e) {
        const msg = String(e).slice(0, 300);
        direct.push({ name: cmd.name, status: 0, durationMs: Date.now() - t0, respBytes: 0, source: 'direct', error: msg });
      }
    }

    // Also benchmark the reported case directly (location filter).
    const dubaiBench: RpcCall[] = [];
    for (const payload of [
      { offset: 0, limit: 50, query: 'dubai', scan: false, favoritesOnly: false, videosOnly: false, personIds: null, personMatch: null, personAlone: false, location: null, tag: null, dateFrom: null, dateTo: null, hasFaces: false, aestheticsMin: null, camera: null, papers: false, nsfwOnly: false, storedOnly: false, notStoredOnly: false, random: false, orderBy: null, albumId: null },
      { offset: 0, limit: 50, query: '', scan: false, favoritesOnly: false, videosOnly: false, personIds: null, personMatch: null, personAlone: false, location: 'Dubai, UAE', tag: null, dateFrom: null, dateTo: null, hasFaces: false, aestheticsMin: null, camera: null, papers: false, nsfwOnly: false, storedOnly: false, notStoredOnly: false, random: false, orderBy: null, albumId: null },
      { offset: 0, limit: 200, query: '', scan: false, favoritesOnly: false, videosOnly: false, personIds: null, personMatch: null, personAlone: false, location: 'Dubai, UAE', tag: null, dateFrom: null, dateTo: null, hasFaces: false, aestheticsMin: null, camera: null, papers: false, nsfwOnly: false, storedOnly: false, notStoredOnly: false, random: false, orderBy: null, albumId: null },
    ]) {
      const t0 = Date.now();
      const res = await rpc<any>(page, 'list_files', payload);
      const body = JSON.stringify(res ?? {});
      dubaiBench.push({ name: `list_files(${payload.query ? 'query=dubai' : 'location=Dubai,UAE'} limit=${payload.limit})`, status: res?.ok ? 200 : 500, durationMs: Date.now() - t0, respBytes: Buffer.byteLength(body), source: 'direct', error: res?.ok ? undefined : String((res as any)?.error) });
    }

    const allCalls = [...rpcCalls, ...direct];
    const byCommand: Record<string, { count: number; durations: number[]; errors: number; bytes: number }> = {};
    for (const c of allCalls) {
      const b = (byCommand[c.name] ??= { count: 0, durations: [], errors: 0, bytes: 0 });
      b.count++; b.durations.push(c.durationMs); b.bytes += c.respBytes; if (c.error || c.status >= 400) b.errors++;
    }
    const commandSummary = Object.entries(byCommand).map(([name, v]) => ({
      name, count: v.count, errors: v.errors, p50ms: round(pct(v.durations, 50)), p95ms: round(pct(v.durations, 95)), maxms: round(Math.max(0, ...v.durations)), avgms: round(v.durations.reduce((a,b)=>a+b,0)/v.durations.length), totalKB: round(v.bytes/1024),
    })).sort((a,b)=>b.maxms-a.maxms || b.totalKB-a.totalKB);

    const seen = new Set(allCalls.map((c) => c.name));
    // Known backend command names (RPC surface) for coverage reporting.
    const knownCommands = [
      'list_files','get_photo_by_id','get_photos_by_ids','get_photo_encoded_batch','get_search_facets','search_facets','find_stories','count_trash','list_trash','toggle_favorite','set_favorites','trash_photo','restore_photo','empty_trash','get_person_photos','list_albums','get_album','get_album_sections','get_album_contents','get_clip_categories','create_album','create_smart_album','update_smart_album_rule','rename_album','delete_album','clear_dismissed_trips','sync_trips','add_album_items','remove_album_items','reorder_album','get_people','get_unnamed_faces','get_person_faces','get_faces_for_photo','get_top_tags','assign_name_to_face','delete_face','merge_people','rename_person','get_photo_ocr','get_photo_transcript','get_model_timings','get_model_timing_averages','find_duplicates','duplicate_stats','trash_duplicate_members','get_heatmap_data','day_counts','list_objects','get_location_names','list_directories','is_initialized','get_config','save_config','add_directory','remove_directory','remove_directory_full','mark_onboarding_complete','get_last_scan_time','get_unindexed_count','get_max_photo_rowid','get_indexing_status','get_storage_usage','check_models','get_model_capabilities','delete_photo_permanently','cleanup_database','resolve_photo_locations','analyze_photo','analyze_photo_model','analyze_model','download_models','abort_indexing','pause_indexing','resume_indexing','index_faces','reload_models','unload_models','set_wallpaper','fetch_original'
    ];
    const missingSafe = knownCommands.filter((c) => !seen.has(c) && !DANGEROUS.has(c));
    const missingDangerous = knownCommands.filter((c) => !seen.has(c) && DANGEROUS.has(c));

    const report = {
      generatedAt: new Date().toISOString(),
      afterDubai,
      dubaiBench,
      interactions,
      commandSummary,
      coverage: { seen: [...seen].sort(), missingSafe, missingDangerous, knownCount: knownCommands.length },
      directErrors,
      note: 'Durations are wall-clock as seen by Playwright (includes RPC + browser overhead). Long tasks are main-thread tasks >50ms (PerformanceObserver).',
    };

    const outDir = path.join(process.cwd(), 'test-results');
    fs.mkdirSync(outDir, { recursive: true });
    const outPath = path.join(outDir, 'perf-rpc-report.json');
    fs.writeFileSync(outPath, JSON.stringify(report, null, 2));

    // Console summary for humans/CI logs.
    console.log('\n=== PERF RPC REPORT ===');
    console.log(`report: ${outPath}`);
    console.log('afterDubai:', JSON.stringify(afterDubai));
    console.log('dubaiBench:', JSON.stringify(dubaiBench));
    console.log('top commands (by max ms):');
    for (const c of commandSummary.slice(0, 12)) console.log(`  ${c.name}\tcount=${c.count}\tp50=${c.p50ms}ms\tp95=${c.p95ms}ms\tmax=${c.maxms}ms\t${c.totalKB}KB\terrors=${c.errors}`);
    console.log('slow interactions:');
    for (const i of interactions.filter((i) => i.longTaskMaxMs > 100 || i.frozenFramesGt200ms > 0 || i.durationMs > 3000)) {
      console.log(`  ${i.label}\tdur=${i.durationMs}ms\tlongMax=${i.longTaskMaxMs}ms\tfrozen=${i.frozenFramesGt200ms}\trpcs=${i.rpcNames.join(',')}`);
    }
    console.log(`coverage: seen=${report.coverage.seen.length}/${knownCommands.length} missingSafe=${missingSafe.length} missingDangerous=${missingDangerous.length}`);
    if (missingSafe.length) console.log('missingSafe:', missingSafe.join(', '));

    // Assertions: the test must actually exercise the app and the Dubai path.
    expect(afterDubai.tiles).toBeGreaterThan(0);
    expect(commandSummary.find((c) => c.name === 'list_files')).toBeTruthy();
    // The reported flow must trigger at least one list_files (initial/search/filter/scroll).
    expect(rpcCalls.filter((c) => c.name === 'list_files').length).toBeGreaterThan(0);
    // We should have exercised a meaningful chunk of the safe backend surface.
    const safeCovered = knownCommands.filter((c) => !DANGEROUS.has(c) && seen.has(c)).length;
    const safeTotal = knownCommands.filter((c) => !DANGEROUS.has(c)).length;
    console.log(`safe coverage: ${safeCovered}/${safeTotal}`);
    expect(safeCovered).toBeGreaterThan(15);
  });
});
