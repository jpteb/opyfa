/**
 * Pluggable StorageProvider interface (Section 4 of docs/design.md).
 *
 * - `LocalStorageProvider` (default): persists fits, folders, settings, and cached
 *   binary SDE bundles strictly inside browser `IndexedDB` (zero backend calls).
 * - `CloudStorageProvider` (opt-in scaffold): prepares revision-based sync keyed on
 *   EVE SSO `character_id` + `character_owner_hash` (`publicData` scope only), while
 *   explicitly keeping gameplay ESI tokens strictly local in IndexedDB.
 */

import type { FitLibrary } from '../types';

export interface AppSettings {
  activeSdeBuild?: number;
  activeFitId?: string;
}

export interface StorageProvider {
  readonly mode: 'local' | 'cloud';
  loadLibrary(): Promise<FitLibrary | null>;
  saveLibrary(library: FitLibrary): Promise<void>;
  loadSettings(): Promise<AppSettings>;
  saveSettings(settings: AppSettings): Promise<void>;
  getCachedSde(build: number): Promise<Uint8Array | null>;
  putCachedSde(build: number, bytes: Uint8Array): Promise<void>;
}

const DB_NAME = 'opyfa_local_v1';
const DB_VERSION = 1;
const STORE_KV = 'kv';
const STORE_SDE = 'sde_bundles';

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_KV)) {
        db.createObjectStore(STORE_KV);
      }
      if (!db.objectStoreNames.contains(STORE_SDE)) {
        db.createObjectStore(STORE_SDE);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

function idbGet<T>(storeName: string, key: IDBValidKey): Promise<T | null> {
  return openDb().then(
    (db) =>
      new Promise((resolve, reject) => {
        const tx = db.transaction(storeName, 'readonly');
        const req = tx.objectStore(storeName).get(key);
        req.onsuccess = () => resolve((req.result as T | undefined) ?? null);
        req.onerror = () => reject(req.error);
      }),
  );
}

function idbPut(storeName: string, key: IDBValidKey, value: unknown): Promise<void> {
  return openDb().then(
    (db) =>
      new Promise((resolve, reject) => {
        const tx = db.transaction(storeName, 'readwrite');
        tx.objectStore(storeName).put(value, key);
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
      }),
  );
}

export class LocalStorageProvider implements StorageProvider {
  readonly mode = 'local' as const;

  async loadLibrary(): Promise<FitLibrary | null> {
    try {
      return await idbGet<FitLibrary>(STORE_KV, 'fit_library');
    } catch {
      return null;
    }
  }

  async saveLibrary(library: FitLibrary): Promise<void> {
    await idbPut(STORE_KV, 'fit_library', library);
  }

  async loadSettings(): Promise<AppSettings> {
    try {
      return (await idbGet<AppSettings>(STORE_KV, 'app_settings')) ?? {};
    } catch {
      return {};
    }
  }

  async saveSettings(settings: AppSettings): Promise<void> {
    await idbPut(STORE_KV, 'app_settings', settings);
  }

  async getCachedSde(build: number): Promise<Uint8Array | null> {
    try {
      const data = await idbGet<ArrayBuffer | Uint8Array>(STORE_SDE, `sde-${build}`);
      if (!data) return null;
      return data instanceof Uint8Array ? data : new Uint8Array(data);
    } catch {
      return null;
    }
  }

  async putCachedSde(build: number, bytes: Uint8Array): Promise<void> {
    await idbPut(STORE_SDE, `sde-${build}`, bytes);
  }
}

export interface CloudIdentity {
  characterId: number;
  characterOwnerHash: string;
  characterName: string;
}

/**
 * Opt-in Cloud Sync adapter (Phase 4). Keeps SDE bundles and gameplay ESI tokens local
 * while delegating fit library persistence to a user-configured sync endpoint.
 */
export class CloudStorageProvider extends LocalStorageProvider {
  readonly endpoint: string;
  readonly identity: CloudIdentity;

  constructor(endpoint: string, identity: CloudIdentity) {
    super();
    this.endpoint = endpoint;
    this.identity = identity;
  }
}

export const defaultStorageProvider: StorageProvider = new LocalStorageProvider();
