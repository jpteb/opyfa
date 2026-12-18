import initWasm, { compile_fuzzwork_sde, WasmDogmaEngine } from '../wasm-pkg/eve_dogma_wasm';
import type { StorageProvider } from '../storage/StorageProvider';
import type {
  HistoricalSdeCatalog,
  HistoricalSdeCatalogEntry,
  SdeManifest,
  SdeManifestEntry,
} from '../types';

let wasmReady: Promise<unknown> | null = null;
const engineCache = new Map<number, WasmDogmaEngine>();

export function formatSdeShortLabel(
  label: string,
  releaseDate: string,
  build: number,
): string {
  // Date-keyed legacy Fuzzwork dumps (2019–2025) use YYYYMMDD as build key
  if (build >= 20000000 && releaseDate) {
    return `${releaseDate} (archive)`;
  }
  if (releaseDate && /^Tranquility\b/i.test(label)) {
    return `${releaseDate} (#${build})`;
  }
  return `${label} (#${build})`;
}

export async function ensureWasmInitialized(): Promise<void> {
  if (!wasmReady) {
    wasmReady = initWasm();
  }
  await wasmReady;
}

function sdeUrl(path: string): string {
  const base = import.meta.env.BASE_URL || '/';
  const normalized = base.endsWith('/') ? base : `${base}/`;
  return `${normalized}sde/${path}`;
}

export async function fetchSdeManifest(): Promise<SdeManifest> {
  const res = await fetch(sdeUrl('sde-manifest.json'), { cache: 'no-cache' });
  if (!res.ok) {
    throw new Error(`Failed to fetch sde-manifest.json (${res.status})`);
  }
  return (await res.json()) as SdeManifest;
}

export async function fetchHistoricalSdeCatalog(): Promise<HistoricalSdeCatalog | null> {
  try {
    const res = await fetch(sdeUrl('sde-catalog.json'), { cache: 'no-cache' });
    if (!res.ok) return null;
    return (await res.json()) as HistoricalSdeCatalog;
  } catch {
    return null;
  }
}

export function evictCachedEngine(build: number): void {
  const existing = engineCache.get(build);
  if (existing) {
    engineCache.delete(build);
    try {
      existing.free();
    } catch {
      // ignore double-free
    }
  }
}

export async function loadSdeEngine(
  entry: SdeManifestEntry,
  storage: StorageProvider,
): Promise<{ engine: WasmDogmaEngine; fromCache: boolean }> {
  await ensureWasmInitialized();

  const existing = engineCache.get(entry.build);
  if (existing) {
    return { engine: existing, fromCache: true };
  }

  let bytes = await storage.getCachedSde(entry.build);
  let fromCache = true;

  if (!bytes) {
    if (entry.source === 'fuzzwork') {
      throw new Error(
        `SDE ${entry.label} is not in local IndexedDB cache. Re-download it via "Load older SDE…".`,
      );
    }
    fromCache = false;
    const res = await fetch(sdeUrl(entry.filename));
    if (!res.ok) {
      throw new Error(`Failed to fetch SDE bundle ${entry.filename} (${res.status})`);
    }
    bytes = new Uint8Array(await res.arrayBuffer());
    await storage.putCachedSde(entry.build, bytes).catch(() => {
      // IndexedDB caching is best-effort (e.g. private browsing restrictions)
    });
  }

  const engine = new WasmDogmaEngine(bytes);
  engineCache.set(entry.build, engine);
  return { engine, fromCache };
}

const FUZZWORK_TABLES = [
  'invCategories',
  'invGroups',
  'invMarketGroups',
  'invMetaTypes',
  'invTypes',
  'dgmAttributeTypes',
  'dgmEffects',
  'dgmTypeAttributes',
  'dgmTypeEffects',
] as const;

type FuzzworkTableName = (typeof FUZZWORK_TABLES)[number];

/**
 * Download 9 raw CSV / CSV.BZ2 tables directly from Fuzzwork, preprocess & strip
 * them locally inside WebAssembly into a compact (~450 KB) gzipped postcard bundle,
 * cache the bundle in IndexedDB, and instantiate a ready `WasmDogmaEngine`.
 */
export async function downloadAndCompileFuzzworkSde(
  entry: HistoricalSdeCatalogEntry,
  storage: StorageProvider,
  fallbackEffectCategoriesJson: string | null,
  onProgress?: (stage: string, pct: number) => void,
): Promise<{ manifestEntry: SdeManifestEntry; engine: WasmDogmaEngine }> {
  await ensureWasmInitialized();

  const suffix = entry.format === 'csv_bz2' ? '.csv.bz2' : '.csv';
  const baseUrl = entry.base_url.endsWith('/') ? entry.base_url : `${entry.base_url}/`;
  const buffers = new Map<FuzzworkTableName, Uint8Array>();

  onProgress?.(`Downloading 0/${FUZZWORK_TABLES.length} tables from Fuzzwork…`, 4);

  // Fetch with concurrency = 3 to keep UI responsive and be polite to Fuzzwork
  let completed = 0;
  let nextIdx = 0;
  const worker = async () => {
    while (nextIdx < FUZZWORK_TABLES.length) {
      const idx = nextIdx++;
      const table = FUZZWORK_TABLES[idx];
      const filename = `${table}${suffix}`;
      const res = await fetch(`${baseUrl}${filename}`);
      if (!res.ok) {
        throw new Error(`Failed to download ${filename} from Fuzzwork (HTTP ${res.status})`);
      }
      const data = new Uint8Array(await res.arrayBuffer());
      buffers.set(table, data);
      completed += 1;
      const pct = Math.round(5 + (completed / FUZZWORK_TABLES.length) * 65);
      onProgress?.(
        `Downloaded ${completed}/${FUZZWORK_TABLES.length} tables (${filename})…`,
        pct,
      );
    }
  };

  await Promise.all([worker(), worker(), worker()]);

  onProgress?.('Decompressing & preprocessing Dogma database in WebAssembly…', 76);
  // Yield one tick so React renders the preprocessing progress state before WASM runs
  await new Promise((resolve) => setTimeout(resolve, 30));

  const compiledBytes = compile_fuzzwork_sde(
    entry.build,
    entry.label,
    entry.release_date,
    buffers.get('invCategories')!,
    buffers.get('invGroups')!,
    buffers.get('invMarketGroups')!,
    buffers.get('invMetaTypes')!,
    buffers.get('invTypes')!,
    buffers.get('dgmAttributeTypes')!,
    buffers.get('dgmEffects')!,
    buffers.get('dgmTypeAttributes')!,
    buffers.get('dgmTypeEffects')!,
    fallbackEffectCategoriesJson ?? undefined,
  );

  // Release raw CSV byte buffers promptly before instantiating engine
  buffers.clear();

  onProgress?.('Caching compact SDE bundle in IndexedDB…', 92);
  await storage.putCachedSde(entry.build, compiledBytes).catch(() => {
    // Best-effort persistence
  });

  const engine = new WasmDogmaEngine(compiledBytes);
  evictCachedEngine(entry.build);
  engineCache.set(entry.build, engine);

  onProgress?.('Ready!', 100);

  const manifestEntry: SdeManifestEntry = {
    build: entry.build,
    label: entry.label,
    release_date: entry.release_date,
    filename: `sde-${entry.build}.bin.gz`,
    size_bytes: compiledBytes.byteLength,
    sha256: null,
    notes: `Manually compiled from Fuzzwork (${entry.format === 'csv_bz2' ? '.csv.bz2' : '.csv'})`,
    source: 'fuzzwork',
  };

  return { manifestEntry, engine };
}

export type { WasmDogmaEngine };
