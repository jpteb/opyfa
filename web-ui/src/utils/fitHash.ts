import type { FitState } from '../types';

function sortRecord<T>(rec: Record<string, T> | undefined): [string, T][] {
  if (!rec) return [];
  return Object.entries(rec).sort(([a], [b]) => a.localeCompare(b));
}

/**
 * Build a deterministic canonical JSON string of a fit's total data
 * (excluding local `id` and organizational `folder`, and normalizing
 * optional defaults such as `undefined` vs `[]` / `null` / `""`).
 */
export function canonicalFitPayload(fit: FitState): string {
  const canonical = {
    name: (fit.name ?? '').trim(),
    ship_type_id: fit.ship_type_id,
    tags: [...(fit.tags ?? [])].sort(),
    modules: (fit.modules ?? []).map((m) => ({
      type_id: m.type_id,
      slot: m.slot,
      state: m.state,
      charge_type_id: m.charge_type_id ?? null,
      mutaplasmid_overrides: sortRecord(m.mutaplasmid_overrides),
      spool_factor: m.spool_factor ?? null,
      rah_resists: m.rah_resists ?? null,
      rah_auto_adapt: Boolean(m.rah_auto_adapt),
    })),
    drones: (fit.drones ?? []).map((d) => ({
      type_id: d.type_id,
      quantity: d.quantity,
      active_count: d.active_count,
    })),
    fighters: (fit.fighters ?? []).map((f) => ({
      type_id: f.type_id,
      quantity: f.quantity,
      active_count: f.active_count,
    })),
    implants: (fit.implants ?? []).map((i) => ({
      type_id: i.type_id,
      active: Boolean(i.active),
    })),
    boosters: (fit.boosters ?? []).map((b) => ({
      type_id: b.type_id,
      active: Boolean(b.active),
    })),
    cargo: (fit.cargo ?? []).map((c) => ({
      type_id: c.type_id,
      quantity: c.quantity,
    })),
    projected: (fit.projected ?? []).map((p) => ({
      type_id: p.type_id,
      active: Boolean(p.active),
      charge_type_id: p.charge_type_id ?? null,
      count: p.count,
    })),
    projected_fits: (fit.projected_fits ?? []).map((p) => ({
      fit_id: p.fit_id,
      active: Boolean(p.active),
      count: p.count,
    })),
    command_bursts: (fit.command_bursts ?? []).map((c) => ({
      type_id: c.type_id,
      active: Boolean(c.active),
      charge_type_id: c.charge_type_id ?? null,
      count: c.count,
    })),
    command_fits: (fit.command_fits ?? []).map((c) => ({
      fit_id: c.fit_id,
      active: Boolean(c.active),
      count: c.count,
    })),
    notes: (fit.notes ?? '').trim(),
    skills: {
      name: fit.skills?.name ?? 'All V',
      default_level: fit.skills?.default_level ?? 5,
      overrides: sortRecord(fit.skills?.overrides),
    },
    damage_profile: {
      em: fit.damage_profile?.em ?? 0.25,
      thermal: fit.damage_profile?.thermal ?? 0.25,
      kinetic: fit.damage_profile?.kinetic ?? 0.25,
      explosive: fit.damage_profile?.explosive ?? 0.25,
    },
  };
  return JSON.stringify(canonical);
}

/**
 * Compute a deterministic 128-bit hex hash (dual 64-bit FNV-1a) of a fit's total canonical data.
 */
export function computeFitContentHash(fit: FitState): string {
  const payload = canonicalFitPayload(fit);
  let h1 = 0xcbf29ce484222325n;
  let h2 = 0x100000001b3c6ef3n;
  const p1 = 0x100000001b3n;
  const p2 = 0x100000001b5n;
  const mask = 0xffffffffffffffffn;

  for (let i = 0; i < payload.length; i++) {
    const c = BigInt(payload.charCodeAt(i));
    h1 = ((h1 ^ c) * p1) & mask;
    h2 = ((h2 ^ (c + BigInt(i & 0xff))) * p2) & mask;
  }

  return h1.toString(16).padStart(16, '0') + h2.toString(16).padStart(16, '0');
}

/**
 * Return the first existing fit in `fits` whose total canonical data hash (and payload)
 * matches `candidate`, or `undefined` if no identical fit exists.
 */
export function findDuplicateFit(fits: FitState[], candidate: FitState): FitState | undefined {
  const targetHash = computeFitContentHash(candidate);
  const targetPayload = canonicalFitPayload(candidate);
  return fits.find(
    (f) => computeFitContentHash(f) === targetHash && canonicalFitPayload(f) === targetPayload,
  );
}
