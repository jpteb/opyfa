import initWasm, { WasmDogmaEngine } from '../wasm-pkg/eve_dogma_wasm';
import type { StorageProvider } from '../storage/StorageProvider';
import type { SdeManifest, SdeManifestEntry } from '../types';

let wasmReady: Promise<unknown> | null = null;
const engineCache = new Map<number, WasmDogmaEngine>();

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

export type { WasmDogmaEngine };
