/**
 * Minimal ambient type definitions for Cloudflare Pages Functions + D1.
 */

export interface D1PreparedStatement {
  bind(...values: unknown[]): D1PreparedStatement;
  first<T = Record<string, unknown>>(colName?: string): Promise<T | null>;
  run(): Promise<{ success: boolean; meta: { changes?: number } }>;
}

export interface D1Database {
  prepare(query: string): D1PreparedStatement;
}

export interface CloudflareEnv {
  DB: D1Database;
  /** Optional: if set in Pages env vars, rejects EVE SSO JWTs issued for other Client IDs. */
  EVE_CLIENT_ID?: string;
}

export interface EventContext<Env = CloudflareEnv> {
  request: Request;
  env: Env;
  params: Record<string, string | string[]>;
  waitUntil(promise: Promise<unknown>): void;
  next(input?: Request | string, init?: RequestInit): Promise<Response>;
}

export type PagesFunction<Env = CloudflareEnv> = (
  context: EventContext<Env>,
) => Response | Promise<Response>;
