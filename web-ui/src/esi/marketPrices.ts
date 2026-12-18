/**
 * Live EVE Online public market price loader (ESI `/latest/markets/prices/`).
 *
 * - Requires zero authentication and supports browser CORS (`access-control-allow-origin: *`).
 * - Caches compact `{ [type_id]: isk }` entries in localStorage for 60 minutes.
 * - Fails silently to an empty map if offline so fitting never blocks.
 */

const ESI_PRICES_URL = 'https://esi.evetech.net/latest/markets/prices/';
const CACHE_KEY = 'opyfa_esi_market_prices_v1';
const CACHE_TTL_MS = 60 * 60 * 1000;

interface EsiPriceRow {
  type_id: number;
  average_price?: number;
  adjusted_price?: number;
}

interface CachedPrices {
  ts: number;
  prices: Record<string, number>;
}

let memoryPrices: Map<number, number> | null = null;
let inflight: Promise<Map<number, number>> | null = null;

export function formatIsk(isk: number | null | undefined): string {
  if (isk == null || !Number.isFinite(isk) || isk <= 0) return '';
  if (isk >= 1e9) return `${Number((isk / 1e9).toFixed(isk >= 10e9 ? 1 : 2))}B`;
  if (isk >= 1e6) return `${Number((isk / 1e6).toFixed(isk >= 100e6 ? 0 : isk >= 10e6 ? 1 : 2))}M`;
  if (isk >= 1e3) return `${Number((isk / 1e3).toFixed(isk >= 100e3 ? 0 : 1))}k`;
  return `${Math.round(isk)}`;
}

export function formatCompactNum(v: number): string {
  const av = Math.abs(v);
  if (av < 1e-6) return '';
  if (av >= 1000) {
    const k = v / 1000;
    const dec = Math.abs(k) >= 100 ? 0 : Math.abs(k) >= 10 ? 1 : 2;
    return `${Number(k.toFixed(dec))}k`;
  }
  if (av >= 100) return `${Math.round(v)}`;
  if (av >= 10) return `${Number(v.toFixed(1))}`;
  return `${Number(v.toFixed(2))}`;
}

export function formatRange(optimalM: number, falloffM: number): string {
  const fmtDist = (m: number): string => {
    if (m >= 1000) {
      const km = m / 1000;
      const dec = km >= 100 ? 0 : 1;
      return `${Number(km.toFixed(dec))}km`;
    }
    return `${Math.round(m)}m`;
  };
  if (optimalM > 0 && falloffM > 0) {
    return `${fmtDist(optimalM)}+${fmtDist(falloffM)}`;
  }
  if (optimalM > 0) {
    return fmtDist(optimalM);
  }
  if (falloffM > 0) {
    return `0km+${fmtDist(falloffM)}`;
  }
  return '';
}

export function formatHeatTime(seconds?: number | null): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds <= 0) return '';
  if (seconds >= 3600) return '>1h';
  const total = Math.round(seconds);
  if (total < 60) return `${total}s`;
  const m = Math.floor(total / 60);
  const s = total % 60;
  return s === 0 ? `${m}m` : `${m}m ${s}s`;
}

export async function fetchMarketPrices(): Promise<Map<number, number>> {
  if (memoryPrices) return memoryPrices;
  if (inflight) return inflight;

  inflight = (async () => {
    // 1. Check fresh localStorage cache
    try {
      const raw = localStorage.getItem(CACHE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as CachedPrices;
        if (parsed && typeof parsed.ts === 'number' && Date.now() - parsed.ts < CACHE_TTL_MS) {
          const map = new Map<number, number>();
          for (const [k, v] of Object.entries(parsed.prices)) {
            map.set(Number(k), v);
          }
          memoryPrices = map;
          return map;
        }
      }
    } catch {
      // ignore storage errors
    }

    // 2. Fetch live public ESI market prices
    try {
      const res = await fetch(ESI_PRICES_URL);
      if (!res.ok) throw new Error(`ESI prices HTTP ${res.status}`);
      const rows = (await res.json()) as EsiPriceRow[];
      const map = new Map<number, number>();
      const obj: Record<string, number> = {};
      for (const row of rows) {
        const price = row.average_price ?? row.adjusted_price ?? 0;
        if (price > 0) {
          map.set(row.type_id, price);
          obj[String(row.type_id)] = Math.round(price);
        }
      }
      memoryPrices = map;
      try {
        localStorage.setItem(CACHE_KEY, JSON.stringify({ ts: Date.now(), prices: obj }));
      } catch {
        // quota exceeded is fine; in-memory map still works
      }
      return map;
    } catch {
      // Offline or blocked — return empty map gracefully
      memoryPrices = new Map<number, number>();
      return memoryPrices;
    }
  })();

  return inflight;
}
