import type { WorkerEnv } from './env';
import { verifyEveBearerToken } from './eveJwt';

const MAX_LIBRARY_BYTES = 5 * 1024 * 1024; // 5 MB safety limit per character library

const CORS_HEADERS: Record<string, string> = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, PUT, OPTIONS',
  'Access-Control-Allow-Headers': 'Authorization, Content-Type',
};

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      'Content-Type': 'application/json; charset=utf-8',
      'Cache-Control': 'no-store',
      ...CORS_HEADERS,
    },
  });
}

interface LibraryRow {
  revision: number;
  updated_at: string;
  library_json: string;
}

interface PutLibraryPayload {
  expected_revision?: number | null;
  library?: unknown;
}

async function handleGetLibrary(request: Request, env: WorkerEnv): Promise<Response> {
  let identity;
  try {
    identity = await verifyEveBearerToken(request, env.EVE_CLIENT_ID?.trim() || undefined);
  } catch (e) {
    return jsonResponse({ error: e instanceof Error ? e.message : 'Unauthorized' }, 401);
  }

  try {
    const row = await env.DB.prepare(
      'SELECT revision, updated_at, library_json FROM synced_libraries WHERE character_id = ?1 AND character_owner_hash = ?2',
    )
      .bind(identity.characterId, identity.characterOwnerHash)
      .first<LibraryRow>();

    if (!row) {
      return jsonResponse({ error: 'No synced library found for this character' }, 404);
    }

    const library = JSON.parse(row.library_json);
    return jsonResponse({
      revision: row.revision,
      updated_at: row.updated_at,
      library,
    });
  } catch (e) {
    return jsonResponse(
      { error: `Database error: ${e instanceof Error ? e.message : String(e)}` },
      500,
    );
  }
}

async function handlePutLibrary(request: Request, env: WorkerEnv): Promise<Response> {
  let identity;
  try {
    identity = await verifyEveBearerToken(request, env.EVE_CLIENT_ID?.trim() || undefined);
  } catch (e) {
    return jsonResponse({ error: e instanceof Error ? e.message : 'Unauthorized' }, 401);
  }

  let body: PutLibraryPayload;
  try {
    const rawText = await request.text();
    if (rawText.length > MAX_LIBRARY_BYTES) {
      return jsonResponse({ error: 'Library payload exceeds 5 MB limit' }, 413);
    }
    body = JSON.parse(rawText) as PutLibraryPayload;
  } catch {
    return jsonResponse({ error: 'Invalid JSON request body' }, 400);
  }

  if (!body || typeof body !== 'object' || !body.library || typeof body.library !== 'object') {
    return jsonResponse({ error: 'Missing library object in request body' }, 400);
  }

  const libraryJson = JSON.stringify(body.library);
  const updatedAt = new Date().toISOString();

  try {
    const existing = await env.DB.prepare(
      'SELECT revision FROM synced_libraries WHERE character_id = ?1 AND character_owner_hash = ?2',
    )
      .bind(identity.characterId, identity.characterOwnerHash)
      .first<{ revision: number }>();

    const currentRev = existing?.revision ?? 0;

    if (
      body.expected_revision !== null &&
      body.expected_revision !== undefined &&
      body.expected_revision !== currentRev
    ) {
      return jsonResponse(
        {
          server_revision: currentRev,
          message: `Revision conflict: server is at revision ${currentRev}, client expected ${body.expected_revision}`,
        },
        409,
      );
    }

    const nextRev = currentRev + 1;
    await env.DB.prepare(
      `INSERT INTO synced_libraries (character_id, character_owner_hash, revision, updated_at, library_json)
       VALUES (?1, ?2, ?3, ?4, ?5)
       ON CONFLICT(character_id, character_owner_hash) DO UPDATE SET
         revision = excluded.revision,
         updated_at = excluded.updated_at,
         library_json = excluded.library_json`,
    )
      .bind(
        identity.characterId,
        identity.characterOwnerHash,
        nextRev,
        updatedAt,
        libraryJson,
      )
      .run();

    return jsonResponse({
      revision: nextRev,
      updated_at: updatedAt,
      library: body.library,
    });
  } catch (e) {
    return jsonResponse(
      { error: `Database error: ${e instanceof Error ? e.message : String(e)}` },
      500,
    );
  }
}

export default {
  async fetch(request: Request, env: WorkerEnv): Promise<Response> {
    const url = new URL(request.url);
    const { pathname } = url;

    if (pathname === '/health') {
      if (request.method === 'OPTIONS') {
        return new Response(null, { status: 204, headers: CORS_HEADERS });
      }
      return jsonResponse({ ok: true, service: 'opyfa-sync-cf-worker' });
    }

    if (pathname === '/api/v1/library') {
      if (request.method === 'OPTIONS') {
        return new Response(null, { status: 204, headers: CORS_HEADERS });
      }
      if (request.method === 'GET') {
        return handleGetLibrary(request, env);
      }
      if (request.method === 'PUT') {
        return handlePutLibrary(request, env);
      }
      return jsonResponse({ error: 'Method not allowed' }, 405);
    }

    if (pathname.startsWith('/api/')) {
      return jsonResponse({ error: 'Not found' }, 404);
    }

    return env.ASSETS.fetch(request);
  },
};
