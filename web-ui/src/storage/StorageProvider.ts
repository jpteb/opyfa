/**
 * Pluggable StorageProvider interface (Section 4 of docs/design.md).
 *
 * - `LocalStorageProvider` (default): persists fits, folders, settings, cached binary
 *   SDE bundles, and local-only gameplay ESI tokens inside browser `IndexedDB`.
 * - `CloudStorageProvider` (opt-in): syncs ONLY fit JSON payloads & folder structures
 *   to a lightweight sync API keyed on verified EVE SSO `(character_id, character_owner_hash)`
 *   using `publicData` scope only and revision-based conflict resolution.
 *   Gameplay ESI tokens (`esi_tokens_local`) NEVER leave IndexedDB.
 */

import type { EveSsoSession } from '../esi/eveSsoPkce';
import type { FitLibrary, SdeManifestEntry, SkillProfile } from '../types';

export interface CloudSyncConfig {
  enabled: boolean;
  endpoint: string;
  clientId: string;
  lastRevision: number;
  lastSyncedAt?: string;
}

export interface AppSettings {
  activeSdeBuild?: number;
  activeFitId?: string;
  openFitIds?: string[];
  esiClientId?: string;
  cloudSync?: CloudSyncConfig;
  savedSkillProfiles?: SkillProfile[];
  customSdeEntries?: SdeManifestEntry[];
}

export interface CloudSyncEnvelope {
  revision: number;
  updated_at: string;
  library: FitLibrary;
}

export interface StorageProvider {
  readonly mode: 'local' | 'cloud';
  loadLibrary(): Promise<FitLibrary | null>;
  saveLibrary(library: FitLibrary): Promise<void>;
  loadSettings(): Promise<AppSettings>;
  saveSettings(settings: AppSettings): Promise<void>;
  getCachedSde(build: number): Promise<Uint8Array | null>;
  putCachedSde(build: number, bytes: Uint8Array): Promise<void>;
  deleteCachedSde(build: number): Promise<void>;
  listCachedSdeBuilds(): Promise<number[]>;
  pruneCachedSdes(keepBuilds: number[]): Promise<void>;
  // Local-only auth token stores (NEVER synced to cloud)
  loadLocalEsiSession(): Promise<EveSsoSession | null>;
  saveLocalEsiSession(session: EveSsoSession | null): Promise<void>;
  loadCloudIdentitySession(): Promise<EveSsoSession | null>;
  saveCloudIdentitySession(session: EveSsoSession | null): Promise<void>;
}

const DB_NAME = 'opyfa_local_v1';
const DB_VERSION = 2;
const STORE_KV = 'kv';
const STORE_SDE = 'sde_bundles';
const STORE_ESI_LOCAL = 'esi_tokens_local';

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
      if (!db.objectStoreNames.contains(STORE_ESI_LOCAL)) {
        db.createObjectStore(STORE_ESI_LOCAL);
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

function idbDelete(storeName: string, key: IDBValidKey): Promise<void> {
  return openDb().then(
    (db) =>
      new Promise((resolve, reject) => {
        const tx = db.transaction(storeName, 'readwrite');
        tx.objectStore(storeName).delete(key);
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
      }),
  );
}

function idbGetAllKeys(storeName: string): Promise<IDBValidKey[]> {
  return openDb().then(
    (db) =>
      new Promise((resolve, reject) => {
        const tx = db.transaction(storeName, 'readonly');
        const req = tx.objectStore(storeName).getAllKeys();
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
      }),
  );
}

export class LocalStorageProvider implements StorageProvider {
  readonly mode: 'local' | 'cloud' = 'local';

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

  async deleteCachedSde(build: number): Promise<void> {
    await idbDelete(STORE_SDE, `sde-${build}`);
  }

  async listCachedSdeBuilds(): Promise<number[]> {
    try {
      const keys = await idbGetAllKeys(STORE_SDE);
      const builds: number[] = [];
      for (const key of keys) {
        if (typeof key === 'string' && key.startsWith('sde-')) {
          const parsed = Number.parseInt(key.slice(4), 10);
          if (Number.isFinite(parsed)) builds.push(parsed);
        }
      }
      return builds;
    } catch {
      return [];
    }
  }

  async pruneCachedSdes(keepBuilds: number[]): Promise<void> {
    try {
      const keep = new Set(keepBuilds.map((b) => `sde-${b}`));
      const keys = await idbGetAllKeys(STORE_SDE);
      await Promise.all(
        keys
          .filter((k) => typeof k === 'string' && k.startsWith('sde-') && !keep.has(k))
          .map((k) => idbDelete(STORE_SDE, k)),
      );
    } catch {
      // Best-effort cache cleanup
    }
  }

  async loadLocalEsiSession(): Promise<EveSsoSession | null> {
    try {
      return await idbGet<EveSsoSession>(STORE_ESI_LOCAL, 'gameplay_esi');
    } catch {
      return null;
    }
  }

  async saveLocalEsiSession(session: EveSsoSession | null): Promise<void> {
    if (!session) {
      await idbDelete(STORE_ESI_LOCAL, 'gameplay_esi');
    } else {
      await idbPut(STORE_ESI_LOCAL, 'gameplay_esi', session);
    }
  }

  async loadCloudIdentitySession(): Promise<EveSsoSession | null> {
    try {
      return await idbGet<EveSsoSession>(STORE_ESI_LOCAL, 'cloud_identity');
    } catch {
      return null;
    }
  }

  async saveCloudIdentitySession(session: EveSsoSession | null): Promise<void> {
    if (!session) {
      await idbDelete(STORE_ESI_LOCAL, 'cloud_identity');
    } else {
      await idbPut(STORE_ESI_LOCAL, 'cloud_identity', session);
    }
  }
}

/**
 * Opt-in Cloud Sync adapter (Phase 4).
 *
 * - Always writes through to local IndexedDB first so offline usage stays instant.
 * - Syncs ONLY `FitLibrary` JSON payloads with the sync API using revision-based
 *   optimistic concurrency (`expected_revision` / `409 Conflict` resolution).
 * - Authenticates via EVE SSO `publicData` Bearer token (server keys strictly on
 *   `character_id` + `character_owner_hash`).
 */
export class CloudStorageProvider extends LocalStorageProvider {
  override readonly mode = 'cloud' as const;
  readonly endpoint: string;
  readonly identitySession: EveSsoSession;
  private revision: number;

  constructor(endpoint: string, identitySession: EveSsoSession, initialRevision = 0) {
    super();
    this.endpoint = endpoint.replace(/\/+$/, '');
    this.identitySession = identitySession;
    this.revision = initialRevision;
  }

  get currentRevision(): number {
    return this.revision;
  }

  private authHeaders(): HeadersInit {
    return {
      Authorization: `Bearer ${this.identitySession.accessToken}`,
      'Content-Type': 'application/json',
    };
  }

  async pullRemote(): Promise<CloudSyncEnvelope | null> {
    const res = await fetch(`${this.endpoint}/api/v1/library`, {
      headers: this.authHeaders(),
    });
    if (res.status === 404) return null;
    if (!res.ok) {
      throw new Error(`Cloud sync pull failed (${res.status})`);
    }
    const env = (await res.json()) as CloudSyncEnvelope;
    this.revision = env.revision;
    await super.saveLibrary(env.library);
    return env;
  }

  async pushRemote(library: FitLibrary, force = false): Promise<CloudSyncEnvelope> {
    await super.saveLibrary(library);
    const res = await fetch(`${this.endpoint}/api/v1/library`, {
      method: 'PUT',
      headers: this.authHeaders(),
      body: JSON.stringify({
        expected_revision: force ? null : this.revision,
        library,
      }),
    });
    if (res.status === 409) {
      const conflict = (await res.json()) as { server_revision: number; message?: string };
      throw new Error(
        `Sync conflict: remote is at revision ${conflict.server_revision} (local ${this.revision}). Pull remote changes or force push.`,
      );
    }
    if (!res.ok) {
      throw new Error(`Cloud sync push failed (${res.status})`);
    }
    const env = (await res.json()) as CloudSyncEnvelope;
    this.revision = env.revision;
    return env;
  }
}

export const defaultStorageProvider: StorageProvider = new LocalStorageProvider();
