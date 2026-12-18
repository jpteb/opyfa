/**
 * Client-side EVE Online OAuth 2.0 PKCE + Direct ESI Client (Section 4 of docs/design.md).
 *
 * - Gameplay ESI tokens live strictly in local IndexedDB (`esi_tokens_local`) and are
 *   explicitly excluded from Cloud Sync and ZIP backups.
 * - Requests go directly from the browser to `login.eveonline.com` and `esi.evetech.net`
 *   with zero backend secret required.
 */

import type { FitState, FittedDrone, FittedModule, SkillProfile, SlotType } from '../types';

export const EVE_SSO_AUTH_URL = 'https://login.eveonline.com/v2/oauth/authorize/';
export const EVE_SSO_TOKEN_URL = 'https://login.eveonline.com/v2/oauth/token';
export const EVE_ESI_BASE_URL = 'https://esi.evetech.net/latest';

export const GAMEPLAY_ESI_SCOPES = [
  'esi-skills.read_skills.v1',
  'esi-clones.read_implants.v1',
  'esi-fittings.read_fittings.v1',
];

export const CLOUD_SYNC_SCOPES = ['publicData'];

export interface EveSsoSession {
  purpose: 'gameplay_esi' | 'cloud_sync';
  clientId: string;
  characterId: number;
  characterName: string;
  characterOwnerHash: string;
  accessToken: string;
  refreshToken: string;
  expiresAtMs: number;
  scopes: string[];
}

interface PendingPkceState {
  purpose: 'gameplay_esi' | 'cloud_sync';
  clientId: string;
  redirectUri: string;
  codeVerifier: string;
  state: string;
  scopes: string[];
}

const PKCE_STORAGE_KEY = 'opyfa_pkce_pending_v1';

function base64UrlEncode(bytes: Uint8Array): string {
  let binary = '';
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function generateRandomVerifier(byteLength = 32): string {
  const arr = new Uint8Array(byteLength);
  crypto.getRandomValues(arr);
  return base64UrlEncode(arr);
}

async function computeS256Challenge(verifier: string): Promise<string> {
  const data = new TextEncoder().encode(verifier);
  const digest = await crypto.subtle.digest('SHA-256', data);
  return base64UrlEncode(new Uint8Array(digest));
}

/** Decode EVE SSO JWT payload (base64url) to extract character_id, name, and owner_hash. */
export function decodeEveJwt(accessToken: string): {
  characterId: number;
  characterName: string;
  characterOwnerHash: string;
  expMs: number;
  scopes: string[];
} {
  const parts = accessToken.split('.');
  if (parts.length < 2) {
    throw new Error('Malformed EVE SSO JWT');
  }
  const b64 = parts[1].replace(/-/g, '+').replace(/_/g, '/');
  const padded = b64 + '='.repeat((4 - (b64.length % 4)) % 4);
  const payload = JSON.parse(atob(padded)) as {
    sub?: string;
    name?: string;
    owner?: string;
    exp?: number;
    scp?: string | string[];
  };

  // EVE sub format: "CHARACTER:EVE:12345678"
  const subParts = (payload.sub ?? '').split(':');
  const characterId = Number(subParts[subParts.length - 1]);
  if (!Number.isFinite(characterId) || characterId <= 0) {
    throw new Error('Missing character ID in EVE SSO token');
  }
  const scopes = Array.isArray(payload.scp)
    ? payload.scp
    : typeof payload.scp === 'string'
      ? [payload.scp]
      : [];

  return {
    characterId,
    characterName: payload.name ?? `Pilot #${characterId}`,
    characterOwnerHash: payload.owner ?? '',
    expMs: (payload.exp ?? Math.floor(Date.now() / 1000) + 1100) * 1000,
    scopes,
  };
}

/**
 * Start an OAuth 2.0 Authorization Code + PKCE redirect to CCP EVE SSO.
 */
export async function beginEvePkceLogin(params: {
  purpose: 'gameplay_esi' | 'cloud_sync';
  clientId: string;
  redirectUri?: string;
  scopes?: string[];
}): Promise<void> {
  const clientId = params.clientId.trim();
  if (!clientId) {
    throw new Error('EVE Developer App Client ID is required');
  }
  const redirectUri =
    params.redirectUri ?? `${window.location.origin}${window.location.pathname}`;
  const scopes =
    params.scopes ??
    (params.purpose === 'cloud_sync' ? CLOUD_SYNC_SCOPES : GAMEPLAY_ESI_SCOPES);

  const codeVerifier = generateRandomVerifier(48);
  const codeChallenge = await computeS256Challenge(codeVerifier);
  const state = generateRandomVerifier(24);

  const pending: PendingPkceState = {
    purpose: params.purpose,
    clientId,
    redirectUri,
    codeVerifier,
    state,
    scopes,
  };
  sessionStorage.setItem(PKCE_STORAGE_KEY, JSON.stringify(pending));

  const authUrl = new URL(EVE_SSO_AUTH_URL);
  authUrl.searchParams.set('response_type', 'code');
  authUrl.searchParams.set('redirect_uri', redirectUri);
  authUrl.searchParams.set('client_id', clientId);
  authUrl.searchParams.set('scope', scopes.join(' '));
  authUrl.searchParams.set('code_challenge', codeChallenge);
  authUrl.searchParams.set('code_challenge_method', 'S256');
  authUrl.searchParams.set('state', state);

  window.location.assign(authUrl.toString());
}

/**
 * Check current URL query parameters for an OAuth callback (`?code=...&state=...`)
 * and exchange the authorization code directly with CCP SSO using the stored PKCE verifier.
 */
export async function completeEvePkceCallbackIfPresent(): Promise<EveSsoSession | null> {
  const url = new URL(window.location.href);
  const code = url.searchParams.get('code');
  const state = url.searchParams.get('state');
  if (!code || !state) return null;

  const rawPending = sessionStorage.getItem(PKCE_STORAGE_KEY);
  sessionStorage.removeItem(PKCE_STORAGE_KEY);

  // Strip OAuth params from browser address bar immediately
  url.searchParams.delete('code');
  url.searchParams.delete('state');
  window.history.replaceState(null, '', url.pathname + url.search + url.hash);

  if (!rawPending) {
    throw new Error('OAuth callback received with no matching PKCE session');
  }
  const pending = JSON.parse(rawPending) as PendingPkceState;
  if (pending.state !== state) {
    throw new Error('OAuth state mismatch (possible CSRF); login aborted');
  }

  const body = new URLSearchParams({
    grant_type: 'authorization_code',
    code,
    client_id: pending.clientId,
    code_verifier: pending.codeVerifier,
  });

  const res = await fetch(EVE_SSO_TOKEN_URL, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body,
  });
  if (!res.ok) {
    const errText = await res.text().catch(() => '');
    throw new Error(`EVE SSO token exchange failed (${res.status}): ${errText}`);
  }
  const tokenData = (await res.json()) as {
    access_token: string;
    refresh_token?: string;
    expires_in?: number;
  };

  const claims = decodeEveJwt(tokenData.access_token);
  return {
    purpose: pending.purpose,
    clientId: pending.clientId,
    characterId: claims.characterId,
    characterName: claims.characterName,
    characterOwnerHash: claims.characterOwnerHash,
    accessToken: tokenData.access_token,
    refreshToken: tokenData.refresh_token ?? '',
    expiresAtMs: claims.expMs,
    scopes: claims.scopes.length > 0 ? claims.scopes : pending.scopes,
  };
}

/** Refresh an expired EVE SSO PKCE session directly with CCP SSO. */
export async function refreshEveSession(session: EveSsoSession): Promise<EveSsoSession> {
  if (Date.now() < session.expiresAtMs - 60_000) {
    return session;
  }
  if (!session.refreshToken) {
    throw new Error('EVE SSO session expired and no refresh token is available');
  }
  const body = new URLSearchParams({
    grant_type: 'refresh_token',
    refresh_token: session.refreshToken,
    client_id: session.clientId,
  });
  const res = await fetch(EVE_SSO_TOKEN_URL, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body,
  });
  if (!res.ok) {
    throw new Error(`EVE SSO token refresh failed (${res.status})`);
  }
  const tokenData = (await res.json()) as {
    access_token: string;
    refresh_token?: string;
  };
  const claims = decodeEveJwt(tokenData.access_token);
  return {
    ...session,
    accessToken: tokenData.access_token,
    refreshToken: tokenData.refresh_token ?? session.refreshToken,
    expiresAtMs: claims.expMs,
  };
}

async function esiGet<T>(session: EveSsoSession, path: string): Promise<{ data: T; session: EveSsoSession }> {
  const validSession = await refreshEveSession(session);
  const res = await fetch(`${EVE_ESI_BASE_URL}${path}`, {
    headers: {
      Authorization: `Bearer ${validSession.accessToken}`,
      Accept: 'application/json',
    },
  });
  if (!res.ok) {
    throw new Error(`ESI request ${path} failed (${res.status})`);
  }
  const data = (await res.json()) as T;
  return { data, session: validSession };
}

/** Fetch live character skills from ESI and map into a `SkillProfile`. */
export async function fetchCharacterSkillProfile(
  session: EveSsoSession,
): Promise<{ profile: SkillProfile; session: EveSsoSession }> {
  interface EsiSkillsResponse {
    skills: { skill_id: number; active_skill_level: number; trained_skill_level: number }[];
    total_sp: number;
  }
  const { data, session: updated } = await esiGet<EsiSkillsResponse>(
    session,
    `/characters/${session.characterId}/skills/`,
  );
  const overrides: Record<string, number> = {};
  for (const s of data.skills) {
    overrides[String(s.skill_id)] = s.active_skill_level;
  }
  return {
    profile: {
      name: `${updated.characterName} (ESI)`,
      default_level: 0,
      overrides,
    },
    session: updated,
  };
}

/** Fetch active clone implants from ESI. */
export async function fetchCharacterImplants(
  session: EveSsoSession,
): Promise<{ implantTypeIds: number[]; session: EveSsoSession }> {
  const { data, session: updated } = await esiGet<number[]>(
    session,
    `/characters/${session.characterId}/implants/`,
  );
  return { implantTypeIds: data, session: updated };
}

/** Map EVE ESI inventory flag name/number to opyfa `SlotType`. */
export function esiFlagToSlot(flag: string | number): SlotType | null {
  if (typeof flag === 'number') {
    if (flag >= 11 && flag <= 18) return 'Low';
    if (flag >= 19 && flag <= 26) return 'Mid';
    if (flag >= 27 && flag <= 34) return 'High';
    if (flag >= 92 && flag <= 94) return 'Rig';
    if (flag >= 125 && flag <= 128) return 'Subsystem';
    if (flag === 87) return 'Drone';
    return null;
  }
  if (flag.startsWith('HiSlot')) return 'High';
  if (flag.startsWith('MedSlot')) return 'Mid';
  if (flag.startsWith('LoSlot')) return 'Low';
  if (flag.startsWith('RigSlot')) return 'Rig';
  if (flag.startsWith('SubSystemSlot')) return 'Subsystem';
  if (flag === 'DroneBay') return 'Drone';
  if (flag === 'Cargo') return 'Cargo';
  return null;
}

/** Fetch saved in-game fittings from ESI and convert into `FitState[]`. */
export async function fetchCharacterFittings(
  session: EveSsoSession,
): Promise<{ fits: FitState[]; session: EveSsoSession }> {
  interface EsiFitting {
    fitting_id: number;
    name: string;
    description: string;
    ship_type_id: number;
    items: { flag: string | number; quantity: number; type_id: number }[];
  }
  const { data, session: updated } = await esiGet<EsiFitting[]>(
    session,
    `/characters/${session.characterId}/fittings/`,
  );

  const fits: FitState[] = data.map((f) => {
    const modules: FittedModule[] = [];
    const drones: FittedDrone[] = [];
    const cargo = [];

    for (const item of f.items) {
      const slot = esiFlagToSlot(item.flag);
      if (slot === 'Drone') {
        drones.push({
          type_id: item.type_id,
          quantity: item.quantity,
          active_count: Math.min(5, item.quantity),
        });
      } else if (slot === 'Cargo') {
        cargo.push({ type_id: item.type_id, quantity: item.quantity });
      } else if (slot) {
        for (let i = 0; i < Math.max(1, item.quantity); i++) {
          modules.push({
            type_id: item.type_id,
            slot,
            state: 'Active',
            charge_type_id: null,
            mutaplasmid_overrides: {},
            spool_factor: null,
          });
        }
      }
    }

    return {
      id: `esi-${f.fitting_id}-${Date.now().toString(36)}`,
      name: f.name,
      ship_type_id: f.ship_type_id,
      folder: `ESI/${updated.characterName}`,
      tags: ['esi'],
      modules,
      drones,
      implants: [],
      boosters: [],
      cargo,
      skills: { name: 'All V', default_level: 5 },
      damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
    };
  });

  return { fits, session: updated };
}
