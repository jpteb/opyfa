/**
 * Public build-time configuration for opyfa.
 *
 * - `EVE_CLIENT_ID`: Public OAuth 2.0 PKCE client identifier registered on
 *   developers.eveonline.com (no client secret is used with PKCE).
 *   Injected via `VITE_EVE_CLIENT_ID` at build time (e.g. GitHub Actions variable).
 * - `SYNC_API_BASE_URL`: Optional override for the Cloud Sync API base URL.
 *   Defaults to same-origin (`""`), which calls `/api/v1/library` served by
 *   Cloudflare Pages Functions + Cloudflare D1.
 */
export const EVE_CLIENT_ID: string = (import.meta.env.VITE_EVE_CLIENT_ID ?? '').trim();

export const SYNC_API_BASE_URL: string = (import.meta.env.VITE_SYNC_API_URL ?? '')
  .trim()
  .replace(/\/+$/, '');
