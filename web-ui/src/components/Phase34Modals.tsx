import React, { useEffect, useMemo, useState } from 'react';
import { formatSdeShortLabel, type WasmDogmaEngine } from '../engine/wasmClient';
import {
  beginEvePkceLogin,
  CLOUD_SYNC_SCOPES,
  GAMEPLAY_ESI_SCOPES,
  type EveSsoSession,
} from '../esi/eveSsoPkce';
import { formatIsk } from '../esi/marketPrices';
import type { CloudSyncConfig } from '../storage/StorageProvider';
import type { FitState, SdeManifest, ShipStats } from '../types';

/* -------------------------------------------------------------------------- */
/*  General Side-by-Side Fit & Cross-SDE Comparison Modal (Phase 4)           */
/* -------------------------------------------------------------------------- */

interface CompareFitsModalProps {
  fits: FitState[];
  initialLeftId: string | null;
  manifest: SdeManifest | null;
  activeBuild: number | null;
  cachedSdeBuilds: Set<number>;
  forcedLeftBuild?: number | null;
  forcedRightBuild?: number | null;
  loadEngineForBuild: (build: number) => Promise<WasmDogmaEngine | null>;
  calculateFitWithEngine: (eng: WasmDogmaEngine, fit: FitState) => ShipStats | null;
  getShipName: (typeId: number) => string;
  getItemName: (typeId: number) => string | null;
  getPrice: (typeId: number) => number | undefined;
  onOpenOlderSdeForSide: (side: 'left' | 'right') => void;
  onClose: () => void;
}

const LOAD_OLDER_SDE_VALUE = '__load_older_sde__';

type DefenseLayerKey = 'shield' | 'armor' | 'hull';
type ResistTone = 'em' | 'therm' | 'kin' | 'exp';

interface CompareRow {
  key: string;
  label: string;
  a: number;
  b: number;
  fmt: (v: number) => string;
  fmtDiff?: (diff: number) => string;
  showRelPct?: boolean;
  invertGood?: boolean;
  layerKey?: DefenseLayerKey;
  subResist?: ResistTone;
  isIskRow?: boolean;
}

function estimateFitIsk(
  fit: FitState | null,
  getPrice: (typeId: number) => number | undefined,
): number {
  if (!fit) return 0;
  const shipPrice = getPrice(fit.ship_type_id) ?? 0;
  const fittingsPrice = fit.modules.reduce((acc, m) => acc + (getPrice(m.type_id) ?? 0), 0);
  const dronesPrice =
    fit.drones.reduce((acc, d) => acc + (getPrice(d.type_id) ?? 0) * d.quantity, 0) +
    (fit.fighters ?? []).reduce((acc, f) => acc + (getPrice(f.type_id) ?? 0) * f.quantity, 0);
  const cargoPrice = fit.cargo.reduce((acc, c) => acc + (getPrice(c.type_id) ?? 0) * c.quantity, 0);
  const implantsPrice = fit.implants.reduce((acc, i) => acc + (getPrice(i.type_id) ?? 0), 0);
  const boostersPrice = fit.boosters.reduce((acc, b) => acc + (getPrice(b.type_id) ?? 0), 0);
  return shipPrice + fittingsPrice + dronesPrice + cargoPrice + implantsPrice + boostersPrice;
}

function collectFitIssues(
  stats: ShipStats | null,
  getItemName: (typeId: number) => string | null,
): string[] {
  if (!stats) return [];
  const issues: string[] = [];
  for (const w of stats.warnings) {
    if (w.kind === 'MissingHull') {
      const name = getItemName(w.type_id);
      issues.push(
        name
          ? `Ship hull unavailable in SDE: ${name} (#${w.type_id})`
          : w.message,
      );
    } else if (w.kind === 'MissingType') {
      const name = getItemName(w.type_id);
      issues.push(
        name
          ? `Missing ${w.slot.toLowerCase()} item in SDE: ${name} (#${w.type_id})`
          : w.message,
      );
    } else if (w.kind === 'ResourceExceeded') {
      const isInt =
        Number.isInteger(w.used) &&
        Number.isInteger(w.output) &&
        (w.resource.includes('Slot') || w.resource.includes('Hardpoint'));
      issues.push(
        isInt
          ? `${w.resource} exceeded (${w.used} / ${w.output})`
          : `${w.resource} exceeded (${w.used.toFixed(1)} / ${w.output.toFixed(1)})`,
      );
    }
  }
  if (stats.drones.bandwidth_used > stats.drones.bandwidth_total + 1e-6) {
    issues.push(
      `Drone bandwidth exceeded (${stats.drones.bandwidth_used.toFixed(0)} / ${stats.drones.bandwidth_total.toFixed(0)} Mbit/s)`,
    );
  }
  if (stats.drones.bay_used_m3 > stats.drones.bay_total_m3 + 1e-6) {
    issues.push(
      `Drone bay exceeded (${stats.drones.bay_used_m3.toFixed(1)} / ${stats.drones.bay_total_m3.toFixed(1)} m³)`,
    );
  }
  if (stats.drones.active_drones > stats.drones.max_active_drones) {
    issues.push(
      `Active drones exceeded (${stats.drones.active_drones} / ${stats.drones.max_active_drones})`,
    );
  }
  return issues;
}

const SideWarningBadge: React.FC<{
  issues: string[];
  align?: 'left' | 'right';
}> = ({ issues, align = 'left' }) => {
  if (issues.length === 0) return null;
  const summary = issues.length === 1 ? '1 issue' : `${issues.length} issues`;
  return (
    <span
      className={`compare-warn-wrap compare-warn-${align}`}
      tabIndex={0}
      aria-label={`Fit compatibility warnings: ${issues.join('; ')}`}
      title={issues.join('\n')}
    >
      <span className="compare-warn-badge">⚠ {summary}</span>
      <div className="compare-warn-popover" role="tooltip">
        <div className="compare-warn-popover-title">SDE / Fitting Warnings</div>
        <ul>
          {issues.map((msg, i) => (
            <li key={i}>{msg}</li>
          ))}
        </ul>
      </div>
    </span>
  );
};

export const CompareFitsModal: React.FC<CompareFitsModalProps> = ({
  fits,
  initialLeftId,
  manifest,
  activeBuild,
  cachedSdeBuilds,
  forcedLeftBuild,
  forcedRightBuild,
  loadEngineForBuild,
  calculateFitWithEngine,
  getShipName,
  getItemName,
  getPrice,
  onOpenOlderSdeForSide,
  onClose,
}) => {
  const defaultBuild = activeBuild ?? manifest?.latest_build ?? manifest?.builds[0]?.build ?? 0;

  const resolveFitDefaultBuild = (fit: FitState | undefined): number => {
    if (fit?.sde_build && manifest?.builds.some((b) => b.build === fit.sde_build)) {
      return fit.sde_build;
    }
    return defaultBuild;
  };

  const initialLeftFit = fits.find((f) => f.id === (initialLeftId ?? fits[0]?.id)) ?? fits[0];
  const initialRightFit = fits.find((f) => f.id !== initialLeftFit?.id) ?? initialLeftFit;

  const [leftId, setLeftId] = useState<string>(initialLeftFit?.id ?? '');
  const [rightId, setRightId] = useState<string>(initialRightFit?.id ?? '');
  const [leftBuild, setLeftBuild] = useState<number>(() => resolveFitDefaultBuild(initialLeftFit));
  const [rightBuild, setRightBuild] = useState<number>(() =>
    resolveFitDefaultBuild(initialRightFit),
  );
  const [expandedLayers, setExpandedLayers] = useState<Record<DefenseLayerKey, boolean>>({
    shield: false,
    armor: false,
    hull: false,
  });

  // Sync if user installed an older SDE via "+ Load older SDE…" from inside this modal
  useEffect(() => {
    if (forcedLeftBuild) setLeftBuild(forcedLeftBuild);
  }, [forcedLeftBuild]);
  useEffect(() => {
    if (forcedRightBuild) setRightBuild(forcedRightBuild);
  }, [forcedRightBuild]);

  const [engineA, setEngineA] = useState<WasmDogmaEngine | null>(null);
  const [engineB, setEngineB] = useState<WasmDogmaEngine | null>(null);
  const [loadingA, setLoadingA] = useState(false);
  const [loadingB, setLoadingB] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    if (!leftBuild) return;
    let cancelled = false;
    setLoadingA(true);
    setLoadError(null);
    loadEngineForBuild(leftBuild)
      .then((eng) => {
        if (!cancelled) setEngineA(eng);
      })
      .catch((e) => {
        if (!cancelled) setLoadError(e instanceof Error ? e.message : String(e));
      })
      .finally(() => {
        if (!cancelled) setLoadingA(false);
      });
    return () => {
      cancelled = true;
    };
  }, [leftBuild, loadEngineForBuild]);

  useEffect(() => {
    if (!rightBuild) return;
    let cancelled = false;
    setLoadingB(true);
    setLoadError(null);
    loadEngineForBuild(rightBuild)
      .then((eng) => {
        if (!cancelled) setEngineB(eng);
      })
      .catch((e) => {
        if (!cancelled) setLoadError(e instanceof Error ? e.message : String(e));
      })
      .finally(() => {
        if (!cancelled) setLoadingB(false);
      });
    return () => {
      cancelled = true;
    };
  }, [rightBuild, loadEngineForBuild]);

  const fitA = useMemo(() => fits.find((f) => f.id === leftId) ?? null, [fits, leftId]);
  const fitB = useMemo(() => fits.find((f) => f.id === rightId) ?? null, [fits, rightId]);

  const statsA = useMemo(
    () => (fitA && engineA ? calculateFitWithEngine(engineA, fitA) : null),
    [fitA, engineA, calculateFitWithEngine],
  );
  const statsB = useMemo(
    () => (fitB && engineB ? calculateFitWithEngine(engineB, fitB) : null),
    [fitB, engineB, calculateFitWithEngine],
  );

  const issuesA = useMemo(() => collectFitIssues(statsA, getItemName), [statsA, getItemName]);
  const issuesB = useMemo(() => collectFitIssues(statsB, getItemName), [statsB, getItemName]);

  const iskA = useMemo(() => estimateFitIsk(fitA, getPrice), [fitA, getPrice]);
  const iskB = useMemo(() => estimateFitIsk(fitB, getPrice), [fitB, getPrice]);

  const labelForBuild = (build: number): string => {
    const entry = manifest?.builds.find((b) => b.build === build);
    return entry ? entry.release_date || entry.label : `#${build}`;
  };

  const handleSameFitDiffSde = () => {
    if (!fitA) return;
    setRightId(fitA.id);
    if (manifest && manifest.builds.length > 1) {
      const alt = manifest.builds.find((b) => b.build !== leftBuild);
      if (alt) setRightBuild(alt.build);
    }
  };

  const toggleLayer = (layer: DefenseLayerKey) => {
    setExpandedLayers((prev) => ({ ...prev, [layer]: !prev[layer] }));
  };

  const rows: CompareRow[] = useMemo(() => {
    if (!statsA || !statsB) return [];
    const n1 = (v: number) => v.toFixed(1);
    const n0 = (v: number) => Math.round(v).toLocaleString();
    const pctFmt = (v: number) => `${(v * 100).toFixed(1)}%`;
    const pctDiffFmt = (d: number) => `${d > 0 ? '+' : ''}${(d * 100).toFixed(1)}%`;
    const iskFmt = (v: number) => (v > 0 ? `${formatIsk(v)} ISK` : '—');
    const iskDiffFmt = (d: number) => `${d > 0 ? '+' : '-'}${formatIsk(Math.abs(d))} ISK`;

    const list: CompareRow[] = [
      { key: 'dps', label: 'Total DPS', a: statsA.offense.total_dps, b: statsB.offense.total_dps, fmt: n1 },
      { key: 'volley', label: 'Volley / Alpha', a: statsA.offense.total_volley, b: statsB.offense.total_volley, fmt: n0 },
    ];
    const mineA = statsA.mining?.total_yield_m3s ?? 0;
    const mineB = statsB.mining?.total_yield_m3s ?? 0;
    if (mineA > 0 || mineB > 0) {
      list.push({ key: 'mining', label: 'Mining Yield (m³/s)', a: mineA, b: mineB, fmt: n1 });
    }

    list.push({
      key: 'ehp',
      label: 'Total EHP',
      a: statsA.defense.total_ehp,
      b: statsB.defense.total_ehp,
      fmt: n0,
    });

    const pushLayer = (layerKey: DefenseLayerKey, label: string) => {
      const layA = statsA.defense[layerKey];
      const layB = statsB.defense[layerKey];
      list.push({
        key: `${layerKey}-ehp`,
        label,
        a: layA.ehp,
        b: layB.ehp,
        fmt: n0,
        layerKey,
      });
      if (expandedLayers[layerKey]) {
        const resists: { k: keyof typeof layA.resists; name: string; tone: ResistTone }[] = [
          { k: 'em', name: 'EM Resist', tone: 'em' },
          { k: 'thermal', name: 'Thermal Resist', tone: 'therm' },
          { k: 'kinetic', name: 'Kinetic Resist', tone: 'kin' },
          { k: 'explosive', name: 'Explosive Resist', tone: 'exp' },
        ];
        for (const r of resists) {
          list.push({
            key: `${layerKey}-${r.k}`,
            label: r.name,
            a: layA.resists[r.k],
            b: layB.resists[r.k],
            fmt: pctFmt,
            fmtDiff: pctDiffFmt,
            showRelPct: false,
            subResist: r.tone,
          });
        }
      }
    };

    pushLayer('shield', 'Shield EHP');
    pushLayer('armor', 'Armor EHP');
    pushLayer('hull', 'Hull EHP');

    list.push(
      { key: 'tank', label: 'Total Tank (EHP/s)', a: statsA.defense.total_tank_ehps, b: statsB.defense.total_tank_ehps, fmt: n1 },
      { key: 'cap-cap', label: 'Cap Capacity (GJ)', a: statsA.capacitor.capacity, b: statsB.capacitor.capacity, fmt: n0 },
      { key: 'cap-delta', label: 'Cap Peak Delta (GJ/s)', a: statsA.capacitor.peak_delta_gjs, b: statsB.capacitor.peak_delta_gjs, fmt: n1 },
      { key: 'vel', label: 'Max Velocity (m/s)', a: statsA.navigation.max_velocity_ms, b: statsB.navigation.max_velocity_ms, fmt: n0 },
      { key: 'align', label: 'Align Time (s)', a: statsA.navigation.align_time_s, b: statsB.navigation.align_time_s, fmt: (v) => `${v.toFixed(2)}s`, invertGood: true },
      { key: 'sig', label: 'Signature Radius (m)', a: statsA.navigation.signature_radius_m, b: statsB.navigation.signature_radius_m, fmt: n0, invertGood: true },
      { key: 'lock', label: 'Lock Range (km)', a: statsA.targeting.max_target_range_m / 1000, b: statsB.targeting.max_target_range_m / 1000, fmt: n1 },
      { key: 'scan', label: 'Scan Resolution (mm)', a: statsA.targeting.scan_resolution_mm, b: statsB.targeting.scan_resolution_mm, fmt: n0 },
      { key: 'cpu-u', label: 'CPU Used (tf)', a: statsA.fitting.cpu_used, b: statsB.fitting.cpu_used, fmt: n1, invertGood: true },
      { key: 'cpu-o', label: 'CPU Output (tf)', a: statsA.fitting.cpu_output, b: statsB.fitting.cpu_output, fmt: n1 },
      { key: 'pg-u', label: 'Powergrid Used (MW)', a: statsA.fitting.power_used, b: statsB.fitting.power_used, fmt: n1, invertGood: true },
      { key: 'pg-o', label: 'Powergrid Output (MW)', a: statsA.fitting.power_output, b: statsB.fitting.power_output, fmt: n1 },
      {
        key: 'isk',
        label: 'Estimated ISK',
        a: iskA,
        b: iskB,
        fmt: iskFmt,
        fmtDiff: iskDiffFmt,
        invertGood: true,
        isIskRow: true,
      },
    );
    return list;
  }, [statsA, statsB, expandedLayers, iskA, iskB]);

  const isLoading = loadingA || loadingB;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box modal-wide"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Compare Fits Side-by-Side"
      >
        <div className="modal-header">
          <h3>Compare Fits &amp; SDE Versions</h3>
          <div className="compare-header-actions">
            {manifest && manifest.builds.length > 1 && fitA && (
              <button
                id="btn-compare-same-fit-sde"
                type="button"
                className="tb-btn"
                onClick={handleSameFitDiffSde}
                title="Compare Fit A against itself under different SDE versions"
              >
                Same Fit, Diff SDE
              </button>
            )}
            <button type="button" className="icon-btn" onClick={onClose}>
              ×
            </button>
          </div>
        </div>

        <div className="compare-pickers">
          <div className={`compare-side-card ${issuesA.length > 0 ? 'compare-side-warn' : ''}`}>
            <div className="compare-picker">
              <div className="compare-picker-head">
                <label className="muted" htmlFor="compare-fit-a">
                  Baseline (Fit A)
                </label>
                <SideWarningBadge issues={issuesA} align="left" />
              </div>
              <select
                id="compare-fit-a"
                className="toolbar-select"
                value={leftId}
                onChange={(e) => {
                  const nextId = e.target.value;
                  setLeftId(nextId);
                  const nextFit = fits.find((f) => f.id === nextId);
                  if (nextFit?.sde_build && manifest?.builds.some((b) => b.build === nextFit.sde_build)) {
                    setLeftBuild(nextFit.sde_build);
                  }
                }}
              >
                {fits.map((f) => (
                  <option key={f.id} value={f.id}>
                    [{getShipName(f.ship_type_id)}] {f.name}
                  </option>
                ))}
              </select>
            </div>
            {manifest && (
              <label className="compare-picker">
                <span className="muted">SDE</span>
                <select
                  id="compare-sde-a"
                  className="toolbar-select mono"
                  value={leftBuild}
                  onChange={(e) => {
                    if (e.target.value === LOAD_OLDER_SDE_VALUE) {
                      onOpenOlderSdeForSide('left');
                      return;
                    }
                    setLeftBuild(Number(e.target.value));
                  }}
                >
                  {manifest.builds.map((b) => (
                    <option key={b.build} value={b.build}>
                      {formatSdeShortLabel(b.label, b.release_date, b.build)}
                      {cachedSdeBuilds.has(b.build) ? ' ✓' : ''}
                    </option>
                  ))}
                  <option value={LOAD_OLDER_SDE_VALUE}>+ Load older SDE…</option>
                </select>
              </label>
            )}
          </div>

          <div className={`compare-side-card ${issuesB.length > 0 ? 'compare-side-warn' : ''}`}>
            <div className="compare-picker">
              <div className="compare-picker-head">
                <label className="muted" htmlFor="compare-fit-b">
                  Candidate (Fit B)
                </label>
                <SideWarningBadge issues={issuesB} align="right" />
              </div>
              <select
                id="compare-fit-b"
                className="toolbar-select"
                value={rightId}
                onChange={(e) => {
                  const nextId = e.target.value;
                  setRightId(nextId);
                  const nextFit = fits.find((f) => f.id === nextId);
                  if (
                    nextId !== leftId &&
                    nextFit?.sde_build &&
                    manifest?.builds.some((b) => b.build === nextFit.sde_build)
                  ) {
                    setRightBuild(nextFit.sde_build);
                  }
                }}
              >
                {fits.map((f) => (
                  <option key={f.id} value={f.id}>
                    [{getShipName(f.ship_type_id)}] {f.name}
                  </option>
                ))}
              </select>
            </div>
            {manifest && (
              <label className="compare-picker">
                <span className="muted">SDE</span>
                <select
                  id="compare-sde-b"
                  className="toolbar-select mono"
                  value={rightBuild}
                  onChange={(e) => {
                    if (e.target.value === LOAD_OLDER_SDE_VALUE) {
                      onOpenOlderSdeForSide('right');
                      return;
                    }
                    setRightBuild(Number(e.target.value));
                  }}
                >
                  {manifest.builds.map((b) => (
                    <option key={b.build} value={b.build}>
                      {formatSdeShortLabel(b.label, b.release_date, b.build)}
                      {cachedSdeBuilds.has(b.build) ? ' ✓' : ''}
                    </option>
                  ))}
                  <option value={LOAD_OLDER_SDE_VALUE}>+ Load older SDE…</option>
                </select>
              </label>
            )}
          </div>
        </div>

        {loadError && <div className="modal-error">{loadError}</div>}

        {isLoading ? (
          <div className="empty-hint">Loading SDE engine for comparison…</div>
        ) : statsA && statsB ? (
          <div className="compare-table-wrap">
            <table className="compare-table mono">
              <thead>
                <tr>
                  <th>Metric</th>
                  <th>
                    {issuesA.length > 0 && (
                      <span className="cmp-th-warn" title={issuesA.join('\n')}>
                        ⚠{' '}
                      </span>
                    )}
                    A · {labelForBuild(leftBuild)}
                  </th>
                  <th>
                    {issuesB.length > 0 && (
                      <span className="cmp-th-warn" title={issuesB.join('\n')}>
                        ⚠{' '}
                      </span>
                    )}
                    B · {labelForBuild(rightBuild)}
                  </th>
                  <th>Delta (B − A)</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => {
                  const diff = r.b - r.a;
                  const threshold = r.subResist ? 0.0005 : 0.01;
                  const hasDiff = Math.abs(diff) >= threshold;
                  const showRelPct = r.showRelPct !== false;
                  const pct = showRelPct && Math.abs(r.a) > 1e-6 ? (diff / r.a) * 100 : null;
                  const isGood = r.invertGood ? diff <= -threshold : diff >= threshold;
                  const isBad = r.invertGood ? diff >= threshold : diff <= -threshold;
                  const formattedDiff = !hasDiff
                    ? '—'
                    : r.fmtDiff
                      ? `${r.fmtDiff(diff)}${pct !== null ? ` (${pct > 0 ? '+' : ''}${pct.toFixed(1)}%)` : ''}`
                      : `${diff > 0 ? '+' : ''}${r.fmt(diff)}${pct !== null ? ` (${pct > 0 ? '+' : ''}${pct.toFixed(1)}%)` : ''}`;

                  const isCollapsible = Boolean(r.layerKey);
                  const isExpanded = r.layerKey ? expandedLayers[r.layerKey] : false;

                  return (
                    <tr
                      key={r.key}
                      className={[
                        isCollapsible ? 'cmp-layer-row' : '',
                        r.subResist ? 'cmp-sub-row' : '',
                        r.isIskRow ? 'cmp-isk-row' : '',
                      ]
                        .filter(Boolean)
                        .join(' ')}
                      onClick={r.layerKey ? () => toggleLayer(r.layerKey!) : undefined}
                      title={
                        r.layerKey
                          ? `Click to ${isExpanded ? 'hide' : 'show'} ${r.layerKey} resistances`
                          : undefined
                      }
                    >
                      <td className={`cmp-label ${r.subResist ? 'cmp-sub-label' : ''}`}>
                        {r.layerKey && (
                          <span className="cmp-chevron" aria-hidden="true">
                            {isExpanded ? '▾' : '▸'}
                          </span>
                        )}
                        {r.subResist && (
                          <span className={`cmp-resist-dot dot-${r.subResist}`} aria-hidden="true" />
                        )}
                        {r.label}
                      </td>
                      <td>{r.fmt(r.a)}</td>
                      <td>{r.fmt(r.b)}</td>
                      <td className={isGood ? 'delta-pos' : isBad ? 'delta-neg' : 'muted'}>
                        {formattedDiff}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="empty-hint">Select fits and SDE versions to compare.</div>
        )}

        <div className="modal-actions">
          <button type="button" className="tb-btn" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/*  Local-Only Gameplay ESI Modal (Phase 3 — OAuth 2.0 PKCE)                  */
/* -------------------------------------------------------------------------- */

interface LocalEsiModalProps {
  session: EveSsoSession | null;
  savedClientId: string;
  onSaveClientId: (clientId: string) => void;
  onSyncSkills: () => Promise<void>;
  onSyncImplants: () => Promise<void>;
  onImportFittings: () => Promise<void>;
  onDisconnect: () => Promise<void>;
  onClose: () => void;
}

export const LocalEsiModal: React.FC<LocalEsiModalProps> = ({
  session,
  savedClientId,
  onSaveClientId,
  onSyncSkills,
  onSyncImplants,
  onImportFittings,
  onDisconnect,
  onClose,
}) => {
  const [clientId, setClientId] = useState(savedClientId);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const callbackUrl = `${window.location.origin}${window.location.pathname}`;

  const runAction = async (label: string, fn: () => Promise<void>) => {
    setBusy(label);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Local EVE ESI Integration"
      >
        <div className="modal-header">
          <h3>Local EVE ESI (OAuth 2.0 PKCE)</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="privacy-callout">
          <strong>Local-Only Guarantee:</strong> Gameplay ESI tokens are stored exclusively in your
          browser&apos;s <code>IndexedDB</code> and requests go directly to{' '}
          <code>esi.evetech.net</code>. Tokens are never sent to Cloud Sync or included in ZIP
          exports.
        </div>

        {session ? (
          <div className="esi-connected-box">
            <div className="kv-row">
              <span>Connected Pilot</span>
              <span className="mono">
                <strong>{session.characterName}</strong> (#{session.characterId})
              </span>
            </div>
            <div className="kv-row">
              <span>Scopes</span>
              <span className="mono muted">{session.scopes.length} gameplay scopes</span>
            </div>
            <div className="esi-action-grid">
              <button
                type="button"
                className="tb-btn tb-btn-accent"
                disabled={busy !== null}
                onClick={() => runAction('skills', onSyncSkills)}
              >
                {busy === 'skills' ? 'Syncing...' : 'Sync Character Skills'}
              </button>
              <button
                type="button"
                className="tb-btn"
                disabled={busy !== null}
                onClick={() => runAction('implants', onSyncImplants)}
              >
                {busy === 'implants' ? 'Loading...' : 'Load Active Implants'}
              </button>
              <button
                type="button"
                className="tb-btn"
                disabled={busy !== null}
                onClick={() => runAction('fittings', onImportFittings)}
              >
                {busy === 'fittings' ? 'Importing...' : 'Import In-Game Fits'}
              </button>
              <button
                type="button"
                className="tb-btn danger-btn"
                disabled={busy !== null}
                onClick={() => runAction('disconnect', onDisconnect)}
              >
                Disconnect &amp; Wipe Tokens
              </button>
            </div>
          </div>
        ) : (
          <div className="form-stack">
            <label className="field-label">
              <span>EVE Developer App Client ID (no secret required — PKCE)</span>
              <input
                id="esi-client-id-input"
                className="dense-input mono"
                value={clientId}
                onChange={(e) => {
                  setClientId(e.target.value);
                  onSaveClientId(e.target.value);
                }}
                placeholder="Paste Client ID from developers.eveonline.com"
              />
            </label>
            <div className="field-label">
              <span>Callback URL to register in EVE Developers Portal</span>
              <input className="dense-input mono" readOnly value={callbackUrl} onFocus={(e) => e.target.select()} />
            </div>
            <div className="muted" style={{ fontSize: 11 }}>
              Scopes requested: <code>{GAMEPLAY_ESI_SCOPES.join(', ')}</code>
            </div>
            <div className="modal-actions">
              <button type="button" className="tb-btn" onClick={onClose}>
                Cancel
              </button>
              <button
                id="btn-esi-pkce-login"
                type="button"
                className="tb-btn tb-btn-accent"
                disabled={!clientId.trim()}
                onClick={() =>
                  runAction('login', () =>
                    beginEvePkceLogin({
                      purpose: 'gameplay_esi',
                      clientId,
                      redirectUri: callbackUrl,
                    }),
                  )
                }
              >
                Sign In with EVE SSO (PKCE)
              </button>
            </div>
          </div>
        )}

        {error && <div className="modal-error">{error}</div>}
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/*  Opt-In Cloud Sync Modal (Phase 4 — EVE SSO publicData Only)               */
/* -------------------------------------------------------------------------- */

interface CloudSyncModalProps {
  config: CloudSyncConfig;
  identitySession: EveSsoSession | null;
  onUpdateConfig: (next: CloudSyncConfig) => void;
  onPull: () => Promise<void>;
  onPush: (force: boolean) => Promise<void>;
  onDisconnect: () => Promise<void>;
  onClose: () => void;
}

export const CloudSyncModal: React.FC<CloudSyncModalProps> = ({
  config,
  identitySession,
  onUpdateConfig,
  onPull,
  onPush,
  onDisconnect,
  onClose,
}) => {
  const [endpoint, setEndpoint] = useState(config.endpoint || 'http://localhost:8787');
  const [clientId, setClientId] = useState(config.clientId || '');
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const callbackUrl = `${window.location.origin}${window.location.pathname}`;

  const runAction = async (label: string, fn: () => Promise<void>) => {
    setBusy(label);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Opt-In Cloud Sync Settings"
      >
        <div className="modal-header">
          <h3>Opt-In Cloud Sync (Minimal EVE SSO)</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="privacy-callout">
          <strong>Strict Identity &amp; Isolation:</strong> Cloud Sync is disabled by default.
          Enabling it authenticates with <strong>only <code>{CLOUD_SYNC_SCOPES[0]}</code></strong>{' '}
          and keys records strictly on <code>(character_id, character_owner_hash)</code>. Character
          transfers rotate the owner hash so previous owners automatically lose access. Gameplay ESI
          tokens are never synced.
        </div>

        <div className="form-stack">
          <label className="field-label">
            <span>Sync API Endpoint (opyfa-sync-server)</span>
            <input
              id="cloud-endpoint-input"
              className="dense-input mono"
              value={endpoint}
              onChange={(e) => {
                setEndpoint(e.target.value);
                onUpdateConfig({ ...config, endpoint: e.target.value });
              }}
              placeholder="https://sync.your-domain.example"
            />
          </label>

          {identitySession ? (
            <div className="esi-connected-box">
              <div className="kv-row">
                <span>Sync Identity</span>
                <span className="mono">
                  <strong>{identitySession.characterName}</strong> (#{identitySession.characterId})
                </span>
              </div>
              <div className="kv-row">
                <span>Owner Hash</span>
                <span className="mono muted">
                  {identitySession.characterOwnerHash.slice(0, 12)}…
                </span>
              </div>
              <div className="kv-row">
                <span>Synced Revision</span>
                <span className="mono">
                  rev #{config.lastRevision}
                  {config.lastSyncedAt ? ` · ${config.lastSyncedAt}` : ''}
                </span>
              </div>

              <div className="esi-action-grid">
                <button
                  type="button"
                  className="tb-btn tb-btn-accent"
                  disabled={busy !== null}
                  onClick={() => runAction('pull', onPull)}
                >
                  {busy === 'pull' ? 'Pulling...' : 'Pull from Cloud'}
                </button>
                <button
                  type="button"
                  className="tb-btn tb-btn-accent"
                  disabled={busy !== null}
                  onClick={() => runAction('push', () => onPush(false))}
                >
                  {busy === 'push' ? 'Pushing...' : 'Push to Cloud'}
                </button>
                <button
                  type="button"
                  className="tb-btn"
                  disabled={busy !== null}
                  onClick={() => runAction('force', () => onPush(true))}
                >
                  Force Push (Resolve Conflict)
                </button>
                <button
                  type="button"
                  className="tb-btn danger-btn"
                  disabled={busy !== null}
                  onClick={() => runAction('disable', onDisconnect)}
                >
                  Disable Sync (Local Only)
                </button>
              </div>
            </div>
          ) : (
            <>
              <label className="field-label">
                <span>EVE SSO Client ID (<code>publicData</code> scope only)</span>
                <input
                  id="cloud-client-id-input"
                  className="dense-input mono"
                  value={clientId}
                  onChange={(e) => {
                    setClientId(e.target.value);
                    onUpdateConfig({ ...config, clientId: e.target.value });
                  }}
                  placeholder="EVE SSO Client ID"
                />
              </label>
              <div className="modal-actions">
                <button type="button" className="tb-btn" onClick={onClose}>
                  Stay Local-Only
                </button>
                <button
                  id="btn-cloud-sso-login"
                  type="button"
                  className="tb-btn tb-btn-accent"
                  disabled={!clientId.trim() || !endpoint.trim()}
                  onClick={() => {
                    onUpdateConfig({ ...config, endpoint, clientId, enabled: true });
                    runAction('cloud-login', () =>
                      beginEvePkceLogin({
                        purpose: 'cloud_sync',
                        clientId,
                        redirectUri: callbackUrl,
                        scopes: CLOUD_SYNC_SCOPES,
                      }),
                    );
                  }}
                >
                  Opt In via EVE SSO (publicData)
                </button>
              </div>
            </>
          )}
        </div>

        {error && <div className="modal-error">{error}</div>}
      </div>
    </div>
  );
};
