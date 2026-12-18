/**
 * Production cryptographic EVE Online SSO JWT verification for Cloudflare Workers / Pages Functions.
 *
 * - Fetches CCP's official JWKS from `https://login.eveonline.com/oauth/jwks` (cached in isolate memory).
 * - Verifies RS256 and ES256 signatures via Web Crypto (`crypto.subtle`).
 * - Validates `iss`, `exp`, `sub` (`CHARACTER:EVE:<id>`), `owner` (`character_owner_hash`),
 *   and optional `azp`/`aud` against `EVE_CLIENT_ID`.
 */

const EVE_JWKS_URL = 'https://login.eveonline.com/oauth/jwks';
const JWKS_CACHE_TTL_MS = 60 * 60 * 1000; // 1 hour

export interface VerifiedEveIdentity {
  characterId: number;
  characterOwnerHash: string;
  characterName: string;
}

interface JwkEntry {
  kid?: string;
  alg?: string;
  kty: string;
  n?: string;
  e?: string;
  crv?: string;
  x?: string;
  y?: string;
}

interface JwksResponse {
  keys: JwkEntry[];
}

interface JwtHeader {
  alg?: string;
  kid?: string;
  typ?: string;
}

interface EveJwtClaims {
  sub?: string;
  owner?: string;
  name?: string;
  iss?: string;
  exp?: number;
  azp?: string;
  aud?: string | string[];
}

let cachedJwks: { keys: JwkEntry[]; fetchedAt: number } | null = null;
const importedKeyCache = new Map<string, CryptoKey>();

function base64UrlToBytes(input: string): Uint8Array<ArrayBuffer> {
  const b64 = input.replace(/-/g, '+').replace(/_/g, '/');
  const padded = b64 + '='.repeat((4 - (b64.length % 4)) % 4);
  const binary = atob(padded);
  const bytes = new Uint8Array(new ArrayBuffer(binary.length));
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function decodeJsonSegment<T>(segment: string): T {
  const bytes = base64UrlToBytes(segment);
  const text = new TextDecoder().decode(bytes);
  return JSON.parse(text) as T;
}

async function fetchJwks(forceRefresh = false): Promise<JwkEntry[]> {
  const now = Date.now();
  if (!forceRefresh && cachedJwks && now - cachedJwks.fetchedAt < JWKS_CACHE_TTL_MS) {
    return cachedJwks.keys;
  }
  const res = await fetch(EVE_JWKS_URL, {
    headers: { Accept: 'application/json' },
  });
  if (!res.ok) {
    throw new Error(`Failed to fetch CCP EVE SSO JWKS (HTTP ${res.status})`);
  }
  const data = (await res.json()) as JwksResponse;
  if (!Array.isArray(data.keys) || data.keys.length === 0) {
    throw new Error('CCP EVE SSO JWKS response contained no keys');
  }
  cachedJwks = { keys: data.keys, fetchedAt: now };
  importedKeyCache.clear();
  return data.keys;
}

async function importJwkForAlg(jwk: JwkEntry, alg: string): Promise<CryptoKey> {
  const cacheKey = `${jwk.kid ?? jwk.kty}:${alg}`;
  const existing = importedKeyCache.get(cacheKey);
  if (existing) return existing;

  let key: CryptoKey;
  if (alg === 'RS256' && jwk.kty === 'RSA') {
    key = await crypto.subtle.importKey(
      'jwk',
      jwk,
      { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
      false,
      ['verify'],
    );
  } else if (alg === 'ES256' && jwk.kty === 'EC') {
    key = await crypto.subtle.importKey(
      'jwk',
      jwk,
      { name: 'ECDSA', namedCurve: jwk.crv ?? 'P-256' },
      false,
      ['verify'],
    );
  } else {
    throw new Error(`Unsupported EVE SSO JWT algorithm: ${alg} (${jwk.kty})`);
  }

  importedKeyCache.set(cacheKey, key);
  return key;
}

async function verifySignature(
  alg: string,
  key: CryptoKey,
  signingInput: string,
  sigBytes: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
  const data = new TextEncoder().encode(signingInput);
  if (alg === 'RS256') {
    return crypto.subtle.verify({ name: 'RSASSA-PKCS1-v1_5' }, key, sigBytes, data);
  }
  if (alg === 'ES256') {
    return crypto.subtle.verify({ name: 'ECDSA', hash: 'SHA-256' }, key, sigBytes, data);
  }
  return false;
}

export async function verifyEveBearerToken(
  request: Request,
  expectedClientId?: string,
): Promise<VerifiedEveIdentity> {
  const auth = request.headers.get('Authorization') ?? '';
  if (!auth.startsWith('Bearer ')) {
    throw new Error('Missing Bearer token');
  }
  const token = auth.slice('Bearer '.length).trim();
  const parts = token.split('.');
  if (parts.length !== 3) {
    throw new Error('Malformed JWT');
  }

  const [headerSeg, payloadSeg, sigSeg] = parts;
  let header: JwtHeader;
  let claims: EveJwtClaims;
  try {
    header = decodeJsonSegment<JwtHeader>(headerSeg);
    claims = decodeJsonSegment<EveJwtClaims>(payloadSeg);
  } catch {
    throw new Error('Invalid JWT encoding');
  }

  const alg = header.alg ?? '';
  if (alg !== 'RS256' && alg !== 'ES256') {
    throw new Error(`Unsupported JWT algorithm: ${alg}`);
  }

  // Validate issuer & expiry before hitting JWKS
  const iss = claims.iss ?? '';
  if (iss !== 'login.eveonline.com' && iss !== 'https://login.eveonline.com') {
    throw new Error('Untrusted JWT issuer');
  }
  const nowSec = Math.floor(Date.now() / 1000);
  if (typeof claims.exp !== 'number' || claims.exp <= nowSec - 15) {
    throw new Error('EVE SSO token expired');
  }

  if (expectedClientId) {
    const audList = Array.isArray(claims.aud)
      ? claims.aud
      : typeof claims.aud === 'string'
        ? [claims.aud]
        : [];
    const matchesClient =
      claims.azp === expectedClientId || audList.includes(expectedClientId);
    if (!matchesClient) {
      throw new Error('Token was not issued for this EVE application');
    }
  }

  // Find matching JWK (refreshing once if CCP rotated keys)
  let keys = await fetchJwks(false);
  let matchingJwk = keys.find(
    (k) => (header.kid ? k.kid === header.kid : true) && (!k.alg || k.alg === alg),
  );
  if (!matchingJwk) {
    keys = await fetchJwks(true);
    matchingJwk = keys.find(
      (k) => (header.kid ? k.kid === header.kid : true) && (!k.alg || k.alg === alg),
    );
  }
  if (!matchingJwk) {
    throw new Error('No matching EVE SSO signing key found');
  }

  const cryptoKey = await importJwkForAlg(matchingJwk, alg);
  const sigBytes = base64UrlToBytes(sigSeg);
  const validSig = await verifySignature(alg, cryptoKey, `${headerSeg}.${payloadSeg}`, sigBytes);
  if (!validSig) {
    throw new Error('Invalid EVE SSO JWT signature');
  }

  const sub = claims.sub ?? '';
  const subParts = sub.split(':');
  const characterId = Number.parseInt(subParts[subParts.length - 1] ?? '', 10);
  if (!Number.isFinite(characterId) || characterId <= 0) {
    throw new Error('Invalid EVE character sub claim');
  }

  const ownerHash = (claims.owner ?? '').trim();
  if (!ownerHash) {
    throw new Error('Missing character_owner_hash (owner) claim');
  }

  return {
    characterId,
    characterOwnerHash: ownerHash,
    characterName: claims.name?.trim() || `Pilot #${characterId}`,
  };
}
