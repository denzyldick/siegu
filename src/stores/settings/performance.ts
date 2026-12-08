/**
 * Performance section of the settings store: scan/ML thread counts, batch
 * delay, memory budget, indexing mode, and the low/balanced/full presets.
 *
 * Extracted from `src/stores/settings.ts` so the god store stays readable.
 * The section owns its own state; `useSettingsStore` composes it and keeps
 * the exact same public API (`performance`, `applyPreset`, …).
 */
import { computed, reactive, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@/services/invoke';
import type { IndexingMode, PerformanceConfig, PerformancePreset } from '@/types/settings';

export interface PerformanceSectionDeps {
  showSnackbar: (text: string, error?: boolean) => void;
  reloadModels: () => Promise<void>;
}

export function createPerformanceSection(deps: PerformanceSectionDeps) {
  const { t } = useI18n();
  const { showSnackbar, reloadModels } = deps;

  const performance = reactive<PerformanceConfig>({
    scanThreads: 4,
    mlThreads: 2,
    batchDelayMs: 0,
    memoryBudgetMb: 0,
    indexingMode: 'immediate',
  });
  const maxThreads = 8;

  const PRESETS = {
    low: { scanThreads: 2, mlThreads: 1, batchDelayMs: 200 },
    balanced: { scanThreads: 4, mlThreads: 2, batchDelayMs: 0 },
    full: { scanThreads: maxThreads, mlThreads: 4, batchDelayMs: 0 },
  } as const;

  const currentPreset = computed<PerformancePreset>(() => {
    const values = {
      scanThreads: performance.scanThreads,
      mlThreads: performance.mlThreads,
      batchDelayMs: performance.batchDelayMs,
    };
    for (const name of ['low', 'balanced', 'full'] as const) {
      if (
        values.scanThreads === PRESETS[name].scanThreads &&
        values.mlThreads === PRESETS[name].mlThreads &&
        values.batchDelayMs === PRESETS[name].batchDelayMs
      ) {
        return name;
      }
    }
    return 'custom';
  });

  // "Skip existing library": when on, only photos added after the cutoff
  // (captured at enable time) are auto-analyzed; the pre-existing backlog
  // is left untouched.
  const analyzeExisting = ref(false);

  async function loadAnalyzeExisting(): Promise<void> {
    try {
      const configStr = await invoke<string>('get_config');
      const config = JSON.parse(configStr) as Record<string, string>;
      // Missing key = analyze everything (the historical default); only an
      // explicit 'false' means the backlog is being skipped.
      analyzeExisting.value = config.analysis_skip_existing !== 'false';
    } catch {
      // silent
    }
  }

  async function setAnalyzeExisting(enabled: boolean): Promise<void> {
    analyzeExisting.value = enabled;
    await invoke('save_config', {
      key: 'analysis_skip_existing',
      value: enabled ? 'true' : 'false',
    });
    if (enabled) {
      const maxRowid = await invoke<number>('get_max_photo_rowid');
      await invoke('save_config', { key: 'analysis_cutoff_rowid', value: String(maxRowid) });
    }
    showSnackbar(t('settings.analyze_existing_set'));
  }

  async function loadPerformanceConfig(): Promise<void> {
    try {
      const configStr = await invoke<string>('get_config');
      const config = JSON.parse(configStr) as Record<string, string>;
      if (config.scan_threads) {
        const val = parseInt(config.scan_threads);
        if (!isNaN(val)) performance.scanThreads = val;
      }
      if (config.ml_threads) {
        const val = parseInt(config.ml_threads);
        if (!isNaN(val)) performance.mlThreads = val;
      }
      if (config.batch_delay_ms) {
        const val = parseInt(config.batch_delay_ms);
        if (!isNaN(val)) performance.batchDelayMs = val;
      }
      if (config.ml_memory_budget_mb) {
        const val = parseInt(config.ml_memory_budget_mb);
        if (!isNaN(val)) performance.memoryBudgetMb = val;
      }
      if (config.indexing_mode) {
        performance.indexingMode = config.indexing_mode as IndexingMode;
      }
    } catch {
      // silent
    }
  }

  async function savePerformanceConfig(): Promise<void> {
    const entries: Array<[string, string]> = [
      ['scan_threads', performance.scanThreads.toString()],
      ['ml_threads', performance.mlThreads.toString()],
      ['batch_delay_ms', performance.batchDelayMs.toString()],
      ['ml_memory_budget_mb', performance.memoryBudgetMb.toString()],
    ];
    for (const [key, value] of entries) {
      await invoke('save_config', { key, value });
    }
  }

  async function applyPreset(preset: Exclude<PerformancePreset, 'custom'>): Promise<void> {
    const values = PRESETS[preset];
    performance.scanThreads = values.scanThreads;
    performance.mlThreads = values.mlThreads;
    performance.batchDelayMs = values.batchDelayMs;
    await savePerformanceConfig();
    await reloadModels();
    showSnackbar(t('settings.preset_applied', { name: t('settings.preset_' + preset) }));
  }

  async function setIndexingMode(mode: string): Promise<void> {
    performance.indexingMode = mode as IndexingMode;
    await invoke('save_config', { key: 'indexing_mode', value: mode });
    if (mode === 'manual') {
      await invoke('abort_indexing');
      showSnackbar(t('settings.indexing_manual_hint'));
    } else {
      showSnackbar(t('settings.indexing_mode_set'));
    }
  }

  async function setMlThreads(value: number): Promise<void> {
    performance.mlThreads = value;
    await invoke('save_config', { key: 'ml_threads', value: value.toString() });
    showSnackbar(t('settings.ai_speed_applied', { cores: value }));
    await reloadModels();
  }

  async function setMemoryBudget(valueMb: number): Promise<void> {
    performance.memoryBudgetMb = valueMb;
    await invoke('save_config', { key: 'ml_memory_budget_mb', value: valueMb.toString() });
    showSnackbar(
      t('settings.memory_budget_applied', {
        size: valueMb === 0 ? t('settings.memory_budget_none') : `${valueMb} MB`,
      }),
    );
    await reloadModels();
  }

  async function setScanThreads(value: number): Promise<void> {
    performance.scanThreads = value;
    await invoke('save_config', { key: 'scan_threads', value: value.toString() });
    showSnackbar(t('settings.scan_threads_applied_hint', { count: value }));
  }

  return {
    performance,
    maxThreads,
    currentPreset,
    analyzeExisting,
    loadAnalyzeExisting,
    setAnalyzeExisting,
    loadPerformanceConfig,
    savePerformanceConfig,
    applyPreset,
    setIndexingMode,
    setMlThreads,
    setMemoryBudget,
    setScanThreads,
  };
}
