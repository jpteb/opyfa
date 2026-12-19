import React, { useMemo, useRef, useState } from 'react';
import { formatCompactNum } from '../esi/marketPrices';
import type {
  FitState,
  GraphKind,
  GraphRequest,
  GraphSeries,
  GraphTargetProfile,
  GraphXAxis,
  ShipStats,
} from '../types';

interface FitGraphsModalProps {
  fits: FitState[];
  activeFitId: string | null;
  getShipName: (typeId: number) => string;
  calculateFitStats: (fit: FitState) => ShipStats | null;
  computeGraphs: (sourceFits: FitState[], req: GraphRequest) => GraphSeries[];
  onClose: () => void;
}

const SERIES_COLORS = [
  '#38bdf8', // sky
  '#f59e0b', // amber
  '#4ade80', // emerald
  '#f472b6', // pink
  '#a78bfa', // violet
  '#fb7185', // rose
];

interface TargetPreset {
  id: string;
  label: string;
  sig_radius_m: number;
  velocity_ms: number;
  angle_deg: number;
  target_ehp: number;
  target_tank_ehps: number;
  resists: [number, number, number, number];
}

const TARGET_PRESETS: TargetPreset[] = [
  {
    id: 'ideal',
    label: 'Stationary Ideal (1000m, 0 m/s)',
    sig_radius_m: 1000,
    velocity_ms: 0,
    angle_deg: 0,
    target_ehp: 50_000,
    target_tank_ehps: 0,
    resists: [0, 0, 0, 0],
  },
  {
    id: 'frigate',
    label: 'Frigate (38m, 1500 m/s)',
    sig_radius_m: 38,
    velocity_ms: 1500,
    angle_deg: 90,
    target_ehp: 6_500,
    target_tank_ehps: 40,
    resists: [0.45, 0.45, 0.5, 0.5],
  },
  {
    id: 'destroyer',
    label: 'Destroyer (72m, 1000 m/s)',
    sig_radius_m: 72,
    velocity_ms: 1000,
    angle_deg: 90,
    target_ehp: 12_000,
    target_tank_ehps: 80,
    resists: [0.5, 0.5, 0.5, 0.5],
  },
  {
    id: 'cruiser',
    label: 'Cruiser (140m, 700 m/s)',
    sig_radius_m: 140,
    velocity_ms: 700,
    angle_deg: 90,
    target_ehp: 35_000,
    target_tank_ehps: 180,
    resists: [0.55, 0.55, 0.55, 0.55],
  },
  {
    id: 'battlecruiser',
    label: 'Battlecruiser (280m, 450 m/s)',
    sig_radius_m: 280,
    velocity_ms: 450,
    angle_deg: 90,
    target_ehp: 65_000,
    target_tank_ehps: 280,
    resists: [0.6, 0.6, 0.6, 0.6],
  },
  {
    id: 'battleship',
    label: 'Battleship (420m, 250 m/s)',
    sig_radius_m: 420,
    velocity_ms: 250,
    angle_deg: 90,
    target_ehp: 130_000,
    target_tank_ehps: 500,
    resists: [0.65, 0.65, 0.65, 0.65],
  },
  {
    id: 'capital',
    label: 'Capital (3500m, 100 m/s)',
    sig_radius_m: 3500,
    velocity_ms: 100,
    angle_deg: 90,
    target_ehp: 1_500_000,
    target_tank_ehps: 4000,
    resists: [0.65, 0.65, 0.65, 0.65],
  },
];

const GRAPH_TABS: { kind: GraphKind; label: string; yUnit: string; timeOnly?: boolean }[] = [
  { kind: 'AppliedDps', label: 'Applied DPS', yUnit: 'DPS' },
  { kind: 'ApplicationEfficiency', label: 'Application %', yUnit: '%' },
  { kind: 'AppliedVolley', label: 'Volley', yUnit: 'HP' },
  { kind: 'CumulativeDamage', label: 'Damage vs Time', yUnit: 'HP', timeOnly: true },
  { kind: 'TimeToKill', label: 'Time to Kill', yUnit: 's' },
  { kind: 'CapacitorPct', label: 'Capacitor %', yUnit: '%', timeOnly: true },
  { kind: 'CapacitorGj', label: 'Capacitor GJ', yUnit: 'GJ', timeOnly: true },
];

function niceTicks(minVal: number, maxVal: number, targetCount = 5): number[] {
  const span = maxVal - minVal;
  if (span <= 1e-9 || !Number.isFinite(span)) return [minVal];
  const rawStep = span / Math.max(1, targetCount);
  const mag = Math.pow(10, Math.floor(Math.log10(rawStep)));
  const norm = rawStep / mag;
  const niceNorm = norm <= 1 ? 1 : norm <= 2 ? 2 : norm <= 2.5 ? 2.5 : norm <= 5 ? 5 : 10;
  const step = niceNorm * mag;
  const start = Math.ceil(minVal / step) * step;
  const ticks: number[] = [];
  for (let v = start; v <= maxVal + step * 1e-6; v += step) {
    ticks.push(Math.abs(v) < 1e-9 ? 0 : Number(v.toPrecision(10)));
  }
  return ticks;
}

function fmtAxisValue(v: number, unit: string): string {
  if (unit === '%') return `${v.toFixed(v >= 10 || v === 0 ? 0 : 1)}%`;
  if (unit === 's') {
    if (v >= 120) return `${(v / 60).toFixed(1)}m`;
    return `${Math.round(v)}s`;
  }
  if (v >= 10_000) return formatCompactNum(v);
  if (v >= 100) return Math.round(v).toString();
  if (v >= 10) return Number(v.toFixed(1)).toString();
  return Number(v.toFixed(2)).toString();
}

function fmtReadoutY(v: number | null, kind: GraphKind): string {
  if (v === null || !Number.isFinite(v)) {
    return kind === 'TimeToKill' ? 'Unbreakable' : '—';
  }
  switch (kind) {
    case 'AppliedDps':
      return `${v >= 1000 ? formatCompactNum(v) : v.toFixed(1)} DPS`;
    case 'AppliedVolley':
      return `${formatCompactNum(v)} HP`;
    case 'ApplicationEfficiency':
      return `${v.toFixed(1)}%`;
    case 'CumulativeDamage':
      return `${formatCompactNum(v)} HP`;
    case 'TimeToKill': {
      const s = Math.round(v);
      const m = Math.floor(s / 60);
      return m > 0 ? `${m}m ${s % 60}s (${v.toFixed(1)}s)` : `${v.toFixed(1)} s`;
    }
    case 'CapacitorPct':
      return `${v.toFixed(1)}%`;
    case 'CapacitorGj':
      return `${formatCompactNum(v)} GJ`;
  }
}

function fmtReadoutX(v: number, xAxis: GraphXAxis): string {
  switch (xAxis) {
    case 'DistanceKm':
      return `${v.toFixed(1)} km`;
    case 'TargetSpeedMs':
      return `${Math.round(v)} m/s`;
    case 'TargetSigM':
      return `${Math.round(v)} m`;
    case 'TimeS':
      return `${v.toFixed(1)} s`;
  }
}

function xAxisLabel(xAxis: GraphXAxis): string {
  switch (xAxis) {
    case 'DistanceKm':
      return 'Distance (km)';
    case 'TargetSpeedMs':
      return 'Target Velocity (m/s)';
    case 'TargetSigM':
      return 'Target Signature Radius (m)';
    case 'TimeS':
      return 'Time (s)';
  }
}

export const FitGraphsModal: React.FC<FitGraphsModalProps> = ({
  fits,
  activeFitId,
  getShipName,
  calculateFitStats,
  computeGraphs,
  onClose,
}) => {
  const initialFitId = activeFitId ?? fits[0]?.id ?? null;
  const [selectedFitIds, setSelectedFitIds] = useState<string[]>(() =>
    initialFitId ? [initialFitId] : [],
  );
  const [addFitChoice, setAddFitChoice] = useState<string>('');

  const [kind, setKind] = useState<GraphKind>('AppliedDps');
  const [xAxis, setXAxis] = useState<GraphXAxis>('DistanceKm');
  const [customXMax, setCustomXMax] = useState<number | null>(null);

  // Target selection: "preset:<id>" or "fit:<fitId>"
  const [targetSource, setTargetSource] = useState<string>('preset:cruiser');
  const [sigM, setSigM] = useState<number>(140);
  const [velMs, setVelMs] = useState<number>(700);
  const [angleDeg, setAngleDeg] = useState<number>(90);
  const [distanceKm, setDistanceKm] = useState<number>(15);
  const [attackerVelMs, setAttackerVelMs] = useState<number>(0);
  const [targetEhp, setTargetEhp] = useState<number>(35_000);
  const [targetTankEhps, setTargetTankEhps] = useState<number>(180);
  const [useTargetResists, setUseTargetResists] = useState<boolean>(false);
  const [applyFitEwar, setApplyFitEwar] = useState<boolean>(true);
  const [includeReloads, setIncludeReloads] = useState<boolean>(true);
  const [showIdealRef, setShowIdealRef] = useState<boolean>(true);

  const [hoverIdx, setHoverIdx] = useState<number | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);

  const plottedFits = useMemo(
    () =>
      selectedFitIds
        .map((id) => fits.find((f) => f.id === id))
        .filter((f): f is FitState => f !== undefined),
    [selectedFitIds, fits],
  );

  // Resolve target saved fit stats if a fit is selected as target
  const targetFitStats = useMemo<ShipStats | null>(() => {
    if (!targetSource.startsWith('fit:')) return null;
    const tid = targetSource.slice('fit:'.length);
    const tf = fits.find((f) => f.id === tid);
    return tf ? calculateFitStats(tf) : null;
  }, [targetSource, fits, calculateFitStats]);

  const activePreset = useMemo<TargetPreset>(() => {
    if (targetSource.startsWith('preset:')) {
      const pid = targetSource.slice('preset:'.length);
      return TARGET_PRESETS.find((p) => p.id === pid) ?? TARGET_PRESETS[3];
    }
    return TARGET_PRESETS[3];
  }, [targetSource]);

  const effectiveXAxis: GraphXAxis = useMemo(() => {
    const tab = GRAPH_TABS.find((t) => t.kind === kind);
    if (tab?.timeOnly) return 'TimeS';
    if (kind !== 'AppliedDps' && xAxis === 'TimeS') return 'DistanceKm';
    return xAxis;
  }, [kind, xAxis]);

  const targetProfile = useMemo<GraphTargetProfile>(() => {
    if (targetFitStats) {
      const s = targetFitStats;
      return {
        sig_radius_m: sigM,
        velocity_ms: velMs,
        angle_deg: angleDeg,
        attacker_velocity_ms: attackerVelMs,
        attacker_angle_deg: 0,
        distance_km: distanceKm,
        use_target_resists: useTargetResists,
        resist_em:
          (s.defense.shield.resists.em + s.defense.armor.resists.em) * 0.5,
        resist_thermal:
          (s.defense.shield.resists.thermal + s.defense.armor.resists.thermal) * 0.5,
        resist_kinetic:
          (s.defense.shield.resists.kinetic + s.defense.armor.resists.kinetic) * 0.5,
        resist_explosive:
          (s.defense.shield.resists.explosive + s.defense.armor.resists.explosive) * 0.5,
        shield_hp: s.defense.shield.hp,
        armor_hp: s.defense.armor.hp,
        hull_hp: s.defense.hull.hp,
        shield_resists: [
          s.defense.shield.resists.em,
          s.defense.shield.resists.thermal,
          s.defense.shield.resists.kinetic,
          s.defense.shield.resists.explosive,
        ],
        armor_resists: [
          s.defense.armor.resists.em,
          s.defense.armor.resists.thermal,
          s.defense.armor.resists.kinetic,
          s.defense.armor.resists.explosive,
        ],
        hull_resists: [
          s.defense.hull.resists.em,
          s.defense.hull.resists.thermal,
          s.defense.hull.resists.kinetic,
          s.defense.hull.resists.explosive,
        ],
        target_ehp: s.defense.total_ehp,
        target_tank_ehps: s.defense.total_tank_ehps,
        apply_fit_ewar: applyFitEwar,
        include_reloads: includeReloads,
      };
    }

    return {
      sig_radius_m: sigM,
      velocity_ms: velMs,
      angle_deg: angleDeg,
      attacker_velocity_ms: attackerVelMs,
      attacker_angle_deg: 0,
      distance_km: distanceKm,
      use_target_resists: useTargetResists,
      resist_em: activePreset.resists[0],
      resist_thermal: activePreset.resists[1],
      resist_kinetic: activePreset.resists[2],
      resist_explosive: activePreset.resists[3],
      shield_hp: 0,
      armor_hp: 0,
      hull_hp: 0,
      target_ehp: targetEhp,
      target_tank_ehps: targetTankEhps,
      apply_fit_ewar: applyFitEwar,
      include_reloads: includeReloads,
    };
  }, [
    targetFitStats,
    activePreset,
    sigM,
    velMs,
    angleDeg,
    attackerVelMs,
    distanceKm,
    useTargetResists,
    targetEhp,
    targetTankEhps,
    applyFitEwar,
    includeReloads,
  ]);

  // First compute a quick range probe or default X bounds
  const defaultXBounds = useMemo<[number, number]>(() => {
    switch (effectiveXAxis) {
      case 'DistanceKm':
        return [0, 80];
      case 'TargetSpeedMs':
        return [0, 3000];
      case 'TargetSigM':
        return [15, 500];
      case 'TimeS':
        return [0, kind === 'CapacitorPct' || kind === 'CapacitorGj' ? 300 : 120];
    }
  }, [effectiveXAxis, kind]);

  // Probe weapon range from plotted fits so Distance auto-scales cleanly
  const probeSeries = useMemo<GraphSeries[]>(() => {
    if (plottedFits.length === 0) return [];
    const xMin = defaultXBounds[0];
    const xMax = customXMax ?? defaultXBounds[1];
    return computeGraphs(plottedFits, {
      kind,
      x_axis: effectiveXAxis,
      x_min: xMin,
      x_max: Math.max(xMin + 1, xMax),
      steps: 180,
      target: targetProfile,
    });
  }, [plottedFits, kind, effectiveXAxis, defaultXBounds, customXMax, targetProfile, computeGraphs]);

  // Auto-scale Distance X-axis to fit the longest weapon range when customXMax is null
  const autoDistanceMax = useMemo<number>(() => {
    if (effectiveXAxis !== 'DistanceKm' || probeSeries.length === 0) return defaultXBounds[1];
    const maxR = Math.max(...probeSeries.map((s) => s.max_weapon_range_km), 15);
    const padded = maxR * 1.15;
    if (padded <= 25) return 25;
    if (padded <= 50) return 50;
    if (padded <= 100) return Math.ceil(padded / 10) * 10;
    if (padded <= 250) return Math.ceil(padded / 25) * 25;
    return Math.min(400, Math.ceil(padded / 50) * 50);
  }, [effectiveXAxis, probeSeries, defaultXBounds]);

  const finalXMin = defaultXBounds[0];
  const finalXMax =
    customXMax ?? (effectiveXAxis === 'DistanceKm' ? autoDistanceMax : defaultXBounds[1]);

  const series = useMemo<GraphSeries[]>(() => {
    if (plottedFits.length === 0) return [];
    if (customXMax !== null || effectiveXAxis !== 'DistanceKm' || finalXMax === defaultXBounds[1]) {
      return probeSeries;
    }
    return computeGraphs(plottedFits, {
      kind,
      x_axis: effectiveXAxis,
      x_min: finalXMin,
      x_max: Math.max(finalXMin + 1, finalXMax),
      steps: 180,
      target: targetProfile,
    });
  }, [
    plottedFits,
    customXMax,
    effectiveXAxis,
    finalXMin,
    finalXMax,
    defaultXBounds,
    probeSeries,
    computeGraphs,
    kind,
    targetProfile,
  ]);

  const handleSelectTargetSource = (val: string) => {
    setTargetSource(val);
    if (val.startsWith('preset:')) {
      const pid = val.slice('preset:'.length);
      const p = TARGET_PRESETS.find((x) => x.id === pid);
      if (p) {
        setSigM(p.sig_radius_m);
        setVelMs(p.velocity_ms);
        setAngleDeg(p.angle_deg);
        setTargetEhp(p.target_ehp);
        setTargetTankEhps(p.target_tank_ehps);
      }
    } else if (val.startsWith('fit:')) {
      const fid = val.slice('fit:'.length);
      const f = fits.find((x) => x.id === fid);
      const st = f ? calculateFitStats(f) : null;
      if (st) {
        setSigM(Math.round(st.navigation.signature_radius_m));
        setVelMs(Math.round(st.navigation.max_velocity_ms));
        setTargetEhp(Math.round(st.defense.total_ehp));
        setTargetTankEhps(Math.round(st.defense.total_tank_ehps));
      }
    }
  };

  // Compute Y-axis bounds & SVG geometry
  const W = 780;
  const H = 340;
  const PAD_L = 62;
  const PAD_R = 18;
  const PAD_T = 18;
  const PAD_B = 38;
  const PLOT_W = W - PAD_L - PAD_R;
  const PLOT_H = H - PAD_T - PAD_B;

  const yUnit = GRAPH_TABS.find((t) => t.kind === kind)?.yUnit ?? '';

  const yMax = useMemo(() => {
    if (kind === 'CapacitorPct') return 100;
    let peak = 0;
    for (const s of series) {
      for (const y of s.ys) {
        if (y !== null && Number.isFinite(y) && y > peak) peak = y;
      }
      if (showIdealRef && kind === 'AppliedDps' && s.ideal_dps > peak) peak = s.ideal_dps;
      if (showIdealRef && kind === 'AppliedVolley' && s.ideal_volley > peak) peak = s.ideal_volley;
    }
    if (kind === 'ApplicationEfficiency') return Math.max(105, Math.ceil(peak / 10) * 10);
    if (peak <= 0) return 100;
    return peak * 1.08;
  }, [series, kind, showIdealRef]);

  const xTicks = useMemo(() => niceTicks(finalXMin, finalXMax, 7), [finalXMin, finalXMax]);
  const yTicks = useMemo(() => niceTicks(0, yMax, 5), [yMax]);

  const toSvgX = (x: number) =>
    PAD_L + ((x - finalXMin) / Math.max(1e-6, finalXMax - finalXMin)) * PLOT_W;
  const toSvgY = (y: number) =>
    PAD_T + PLOT_H - (Math.max(0, Math.min(yMax, y)) / Math.max(1e-6, yMax)) * PLOT_H;

  // Build SVG path strings (splitting on null gaps for TimeToKill)
  const seriesPaths = useMemo(() => {
    const xSpan = Math.max(1e-6, finalXMax - finalXMin);
    const ySpan = Math.max(1e-6, yMax);
    const sx = (x: number) => PAD_L + ((x - finalXMin) / xSpan) * PLOT_W;
    const sy = (y: number) => PAD_T + PLOT_H - (Math.max(0, Math.min(yMax, y)) / ySpan) * PLOT_H;

    return series.map((s) => {
      const segments: string[] = [];
      let cur = '';
      for (let i = 0; i < s.xs.length; i++) {
        const y = s.ys[i];
        if (y === null || !Number.isFinite(y)) {
          if (cur) {
            segments.push(cur);
            cur = '';
          }
          continue;
        }
        const px = sx(s.xs[i]).toFixed(1);
        const py = sy(y).toFixed(1);
        cur += cur ? ` L ${px} ${py}` : `M ${px} ${py}`;
      }
      if (cur) segments.push(cur);

      // Area fill path only when 1 fit & single continuous segment
      let areaPath = '';
      if (series.length === 1 && segments.length === 1 && s.xs.length > 1) {
        const firstIdx = s.ys.findIndex((y) => y !== null);
        let lastIdx = -1;
        for (let i = s.ys.length - 1; i >= 0; i--) {
          if (s.ys[i] !== null) {
            lastIdx = i;
            break;
          }
        }
        if (firstIdx >= 0 && lastIdx > firstIdx) {
          const baseY = (PAD_T + PLOT_H).toFixed(1);
          areaPath = `${segments[0]} L ${sx(s.xs[lastIdx]).toFixed(1)} ${baseY} L ${sx(s.xs[firstIdx]).toFixed(1)} ${baseY} Z`;
        }
      }

      return { d: segments.join(' '), areaPath };
    });
  }, [series, finalXMin, finalXMax, yMax, PLOT_W, PLOT_H]);

  const handleSvgPointerMove = (e: React.MouseEvent<SVGSVGElement>) => {
    const svg = svgRef.current;
    const refSeries = series[0];
    if (!svg || !refSeries || refSeries.xs.length === 0) return;
    const rect = svg.getBoundingClientRect();
    const relX = ((e.clientX - rect.left) / rect.width) * W;
    if (relX < PAD_L || relX > W - PAD_R) {
      setHoverIdx(null);
      return;
    }
    const frac = (relX - PAD_L) / PLOT_W;
    const idx = Math.round(frac * (refSeries.xs.length - 1));
    setHoverIdx(Math.max(0, Math.min(refSeries.xs.length - 1, idx)));
  };

  const addableFits = fits.filter((f) => !selectedFitIds.includes(f.id));
  const hoveredX = hoverIdx !== null && series[0] ? series[0].xs[hoverIdx] : null;
  const hoverSvgX = hoveredX !== null ? toSvgX(hoveredX) : null;
  const tooltipOnLeft = hoverSvgX !== null && hoverSvgX > W * 0.62;

  const isCapGraph = kind === 'CapacitorPct' || kind === 'CapacitorGj';
  const isTimeOnly = GRAPH_TABS.find((t) => t.kind === kind)?.timeOnly ?? false;
  const primaryFitStats = plottedFits[0] ? calculateFitStats(plottedFits[0]) : null;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box graph-modal"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Fit Graphs"
      >
        <div className="modal-header">
          <div className="graph-header-left">
            <h3>Fit Graphs</h3>
            <span className="muted" style={{ fontSize: 11 }}>
              Pyfa-style Combat Application, Time-to-Kill &amp; Capacitor Curves
            </span>
          </div>
          <button type="button" className="icon-btn" onClick={onClose} title="Close">
            ×
          </button>
        </div>

        {/* Graph Type Tabs + X-Axis Controls */}
        <div className="graph-toolbar">
          <div className="graph-kind-tabs" role="tablist">
            {GRAPH_TABS.map((t) => (
              <button
                key={t.kind}
                type="button"
                role="tab"
                aria-selected={kind === t.kind}
                className={`graph-tab ${kind === t.kind ? 'active' : ''}`}
                onClick={() => {
                  setKind(t.kind);
                  setCustomXMax(null);
                  setHoverIdx(null);
                }}
              >
                {t.label}
              </button>
            ))}
          </div>

          <div className="graph-axis-controls">
            {!isTimeOnly && (
              <label className="graph-inline-field">
                <span className="muted">X Axis</span>
                <select
                  className="toolbar-select"
                  value={effectiveXAxis}
                  onChange={(e) => {
                    setXAxis(e.target.value as GraphXAxis);
                    setCustomXMax(null);
                    setHoverIdx(null);
                  }}
                >
                  <option value="DistanceKm">Distance (km)</option>
                  <option value="TargetSpeedMs">Target Velocity (m/s)</option>
                  <option value="TargetSigM">Target Signature (m)</option>
                  {kind === 'AppliedDps' && <option value="TimeS">Time (s)</option>}
                </select>
              </label>
            )}
            <label className="graph-inline-field">
              <span className="muted">Max X</span>
              <input
                type="number"
                className="graph-num-input mono"
                min={5}
                max={10000}
                value={Math.round(finalXMax)}
                onChange={(e) => {
                  const v = Number(e.target.value);
                  setCustomXMax(Number.isFinite(v) && v > 0 ? v : null);
                }}
              />
            </label>
            {customXMax !== null && (
              <button
                type="button"
                className="tb-btn"
                onClick={() => setCustomXMax(null)}
                title="Reset X-axis range to auto"
              >
                Auto
              </button>
            )}
          </div>
        </div>

        {/* Interactive SVG Chart */}
        <div className="graph-canvas-wrap">
          {series.length === 0 ? (
            <div className="empty-hint">Select at least one fit below to plot.</div>
          ) : (
            <div className="graph-svg-container">
              <svg
                ref={svgRef}
                className="graph-svg"
                viewBox={`0 0 ${W} ${H}`}
                onMouseMove={handleSvgPointerMove}
                onMouseLeave={() => setHoverIdx(null)}
              >
                {/* Plot background */}
                <rect
                  x={PAD_L}
                  y={PAD_T}
                  width={PLOT_W}
                  height={PLOT_H}
                  fill="rgba(10, 15, 24, 0.72)"
                  stroke="rgba(148, 163, 184, 0.2)"
                  strokeWidth={1}
                />

                {/* Horizontal Y gridlines & labels */}
                {yTicks.map((tv) => {
                  const py = toSvgY(tv);
                  return (
                    <g key={`y-${tv}`}>
                      <line
                        x1={PAD_L}
                        x2={W - PAD_R}
                        y1={py}
                        y2={py}
                        stroke="rgba(148, 163, 184, 0.12)"
                        strokeWidth={1}
                      />
                      <text
                        x={PAD_L - 7}
                        y={py + 3.5}
                        textAnchor="end"
                        className="graph-tick-label"
                      >
                        {fmtAxisValue(tv, yUnit)}
                      </text>
                    </g>
                  );
                })}

                {/* Vertical X gridlines & labels */}
                {xTicks.map((tv) => {
                  const px = toSvgX(tv);
                  return (
                    <g key={`x-${tv}`}>
                      <line
                        x1={px}
                        x2={px}
                        y1={PAD_T}
                        y2={PAD_T + PLOT_H}
                        stroke="rgba(148, 163, 184, 0.12)"
                        strokeWidth={1}
                      />
                      <text
                        x={px}
                        y={PAD_T + PLOT_H + 15}
                        textAnchor="middle"
                        className="graph-tick-label"
                      >
                        {fmtAxisValue(
                          tv,
                          effectiveXAxis === 'TimeS' ? 's' : '',
                        )}
                      </text>
                    </g>
                  );
                })}

                {/* Axis title */}
                <text
                  x={PAD_L + PLOT_W / 2}
                  y={H - 6}
                  textAnchor="middle"
                  className="graph-axis-title"
                >
                  {xAxisLabel(effectiveXAxis)}
                </text>

                {/* Peak cap recharge reference line (25%) */}
                {kind === 'CapacitorPct' && (
                  <g>
                    <line
                      x1={PAD_L}
                      x2={W - PAD_R}
                      y1={toSvgY(25)}
                      y2={toSvgY(25)}
                      stroke="rgba(250, 204, 21, 0.35)"
                      strokeDasharray="4 4"
                      strokeWidth={1}
                    />
                    <text
                      x={W - PAD_R - 4}
                      y={toSvgY(25) - 4}
                      textAnchor="end"
                      className="graph-ref-label"
                    >
                      25% Peak Regen
                    </text>
                  </g>
                )}

                {/* Ideal sheet DPS / Volley dashed reference lines */}
                {showIdealRef &&
                  (kind === 'AppliedDps' || kind === 'AppliedVolley') &&
                  series.map((s, sIdx) => {
                    const idealVal = kind === 'AppliedDps' ? s.ideal_dps : s.ideal_volley;
                    if (idealVal <= 0 || idealVal > yMax) return null;
                    const color = SERIES_COLORS[sIdx % SERIES_COLORS.length];
                    return (
                      <line
                        key={`ref-${s.fit_id}`}
                        x1={PAD_L}
                        x2={W - PAD_R}
                        y1={toSvgY(idealVal)}
                        y2={toSvgY(idealVal)}
                        stroke={color}
                        strokeOpacity={0.32}
                        strokeDasharray="5 4"
                        strokeWidth={1}
                      />
                    );
                  })}

                {/* Series area fill & curve lines */}
                {series.map((s, sIdx) => {
                  const color = SERIES_COLORS[sIdx % SERIES_COLORS.length];
                  const pathInfo = seriesPaths[sIdx];
                  if (!pathInfo?.d) return null;
                  return (
                    <g key={s.fit_id}>
                      {pathInfo.areaPath && (
                        <path d={pathInfo.areaPath} fill={color} fillOpacity={0.11} />
                      )}
                      <path
                        d={pathInfo.d}
                        fill="none"
                        stroke={color}
                        strokeWidth={2.2}
                        strokeLinejoin="round"
                        strokeLinecap="round"
                      />
                    </g>
                  );
                })}

                {/* Hover Crosshair + Data Points */}
                {hoverIdx !== null && hoverSvgX !== null && (
                  <g>
                    <line
                      x1={hoverSvgX}
                      x2={hoverSvgX}
                      y1={PAD_T}
                      y2={PAD_T + PLOT_H}
                      stroke="rgba(226, 232, 240, 0.45)"
                      strokeDasharray="3 3"
                      strokeWidth={1}
                    />
                    {series.map((s, sIdx) => {
                      const y = s.ys[hoverIdx];
                      if (y === null || !Number.isFinite(y)) return null;
                      const color = SERIES_COLORS[sIdx % SERIES_COLORS.length];
                      return (
                        <circle
                          key={`dot-${s.fit_id}`}
                          cx={hoverSvgX}
                          cy={toSvgY(y)}
                          r={4}
                          fill={color}
                          stroke="#0b111b"
                          strokeWidth={1.5}
                        />
                      );
                    })}
                  </g>
                )}
              </svg>

              {/* Floating Hover Readout Tooltip */}
              {hoverIdx !== null && hoveredX !== null && (
                <div
                  className={`graph-tooltip mono ${tooltipOnLeft ? 'left' : 'right'}`}
                >
                  <div className="graph-tooltip-x">
                    {xAxisLabel(effectiveXAxis).replace(/\s*\(.+\)/, '')}:{' '}
                    <strong>{fmtReadoutX(hoveredX, effectiveXAxis)}</strong>
                  </div>
                  {series.map((s, sIdx) => {
                    const y = s.ys[hoverIdx] ?? null;
                    const color = SERIES_COLORS[sIdx % SERIES_COLORS.length];
                    const effPct =
                      kind === 'AppliedDps' && y !== null && s.ideal_dps > 1e-6
                        ? ` (${((y / s.ideal_dps) * 100).toFixed(0)}%)`
                        : '';
                    return (
                      <div key={s.fit_id} className="graph-tooltip-row">
                        <span className="graph-swatch" style={{ background: color }} />
                        <span className="graph-tooltip-name">
                          [{s.ship_name}] {s.fit_name}
                        </span>
                        <span className="graph-tooltip-val">
                          {fmtReadoutY(y, kind)}
                          {effPct && <span className="muted">{effPct}</span>}
                        </span>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Bottom 2-Column Controls: Source Fits + Target Profile */}
        <div className="graph-controls-grid">
          {/* Source Fits Panel */}
          <div className="graph-panel">
            <div className="graph-panel-head">
              <span className="graph-panel-title">Plotted Fits ({series.length})</span>
              {addableFits.length > 0 && selectedFitIds.length < SERIES_COLORS.length && (
                <div className="graph-add-fit-row">
                  <select
                    className="toolbar-select"
                    value={addFitChoice}
                    onChange={(e) => {
                      const val = e.target.value;
                      if (val && !selectedFitIds.includes(val)) {
                        setSelectedFitIds((prev) => [...prev, val]);
                      }
                      setAddFitChoice('');
                    }}
                  >
                    <option value="">+ Overlay fit to compare…</option>
                    {addableFits.map((f) => (
                      <option key={f.id} value={f.id}>
                        [{getShipName(f.ship_type_id)}] {f.name}
                      </option>
                    ))}
                  </select>
                </div>
              )}
            </div>

            <div className="graph-fit-list">
              {series.map((s, sIdx) => {
                const color = SERIES_COLORS[sIdx % SERIES_COLORS.length];
                return (
                  <div key={s.fit_id} className="graph-fit-chip">
                    <span className="graph-swatch" style={{ background: color }} />
                    <div className="graph-fit-meta">
                      <div className="graph-fit-name">
                        <strong>[{s.ship_name}]</strong> {s.fit_name}
                      </div>
                      <div className="graph-fit-sub mono muted">
                        {isCapGraph ? (
                          s.cap_stable ? (
                            <span className="delta-pos">
                              Cap Stable {s.cap_stable_pct.toFixed(1)}%
                            </span>
                          ) : (
                            <span className="delta-neg">
                              Cap Lasts{' '}
                              {s.cap_time_to_empty_s != null
                                ? `${Math.round(s.cap_time_to_empty_s)}s`
                                : '—'}
                            </span>
                          )
                        ) : (
                          <>
                            Ideal {s.ideal_dps.toFixed(1)} DPS · Max Range{' '}
                            {s.max_weapon_range_km.toFixed(1)} km
                            {s.ewar_summary.length > 0 && (
                              <span className="graph-ewar-tag">
                                {' '}
                                · {s.ewar_summary.join(', ')}
                              </span>
                            )}
                          </>
                        )}
                      </div>
                    </div>
                    {series.length > 1 && (
                      <button
                        type="button"
                        className="icon-btn danger"
                        title="Remove from graph"
                        onClick={() =>
                          setSelectedFitIds((prev) => prev.filter((id) => id !== s.fit_id))
                        }
                      >
                        ×
                      </button>
                    )}
                  </div>
                );
              })}
            </div>
          </div>

          {/* Target & Combat Parameters Panel */}
          <div className="graph-panel">
            <div className="graph-panel-head">
              <span className="graph-panel-title">
                {isCapGraph ? 'Capacitor Simulation' : 'Target Profile & Combat'}
              </span>
            </div>

            {isCapGraph ? (
              <div className="muted" style={{ fontSize: 11.5, lineHeight: 1.5 }}>
                Plots exact discrete-event capacitor capacity over time using EVE&apos;s nonlinear
                recharge formula, active module cycles, and Capacitor Booster injections/reloads.
                Overlay another fit on the left to compare cap endurance side-by-side.
              </div>
            ) : (
              <div className="graph-target-form">
                <label className="graph-target-select-row">
                  <span className="muted">Target</span>
                  <select
                    className="toolbar-select"
                    value={targetSource}
                    onChange={(e) => handleSelectTargetSource(e.target.value)}
                  >
                    <optgroup label="Standard Hull Presets">
                      {TARGET_PRESETS.map((p) => (
                        <option key={p.id} value={`preset:${p.id}`}>
                          {p.label}
                        </option>
                      ))}
                    </optgroup>
                    {fits.length > 0 && (
                      <optgroup label="Saved Library Fits">
                        {fits.map((f) => (
                          <option key={f.id} value={`fit:${f.id}`}>
                            [{getShipName(f.ship_type_id)}] {f.name}
                          </option>
                        ))}
                      </optgroup>
                    )}
                  </select>
                </label>

                <div className="graph-params-grid">
                  {effectiveXAxis !== 'TargetSigM' && (
                    <label className="graph-param">
                      <span className="muted">Target Sig (m)</span>
                      <input
                        type="number"
                        className="graph-num-input mono"
                        min={1}
                        max={20000}
                        value={sigM}
                        onChange={(e) => setSigM(Math.max(1, Number(e.target.value) || 1))}
                      />
                    </label>
                  )}

                  {effectiveXAxis !== 'TargetSpeedMs' && (
                    <label className="graph-param">
                      <span className="muted">Target Speed (m/s)</span>
                      <input
                        type="number"
                        className="graph-num-input mono"
                        min={0}
                        max={20000}
                        value={velMs}
                        onChange={(e) => setVelMs(Math.max(0, Number(e.target.value) || 0))}
                      />
                    </label>
                  )}

                  {effectiveXAxis !== 'DistanceKm' && (
                    <label className="graph-param">
                      <span className="muted">Distance (km)</span>
                      <input
                        type="number"
                        className="graph-num-input mono"
                        min={0}
                        max={500}
                        step={1}
                        value={distanceKm}
                        onChange={(e) => setDistanceKm(Math.max(0, Number(e.target.value) || 0))}
                      />
                    </label>
                  )}

                  <label className="graph-param">
                    <span className="muted">Orbit Angle ({angleDeg}°)</span>
                    <input
                      type="range"
                      min={0}
                      max={90}
                      step={5}
                      value={angleDeg}
                      onChange={(e) => setAngleDeg(Number(e.target.value))}
                      title="0° = approaching/kiting straight (0 transversal), 90° = perpendicular orbit (100% transversal)"
                    />
                  </label>

                  <label className="graph-param">
                    <span className="muted">
                      Own Speed (m/s)
                      {primaryFitStats && primaryFitStats.navigation.max_velocity_ms > 0 && (
                        <button
                          type="button"
                          className="graph-mini-link"
                          onClick={() =>
                            setAttackerVelMs(
                              Math.round(primaryFitStats.navigation.max_velocity_ms),
                            )
                          }
                          title="Set to active fit's max speed"
                        >
                          max
                        </button>
                      )}
                    </span>
                    <input
                      type="number"
                      className="graph-num-input mono"
                      min={0}
                      max={20000}
                      value={attackerVelMs}
                      onChange={(e) =>
                        setAttackerVelMs(Math.max(0, Number(e.target.value) || 0))
                      }
                    />
                  </label>

                  {kind === 'TimeToKill' && !targetFitStats && (
                    <>
                      <label className="graph-param">
                        <span className="muted">Target EHP</span>
                        <input
                          type="number"
                          className="graph-num-input mono"
                          min={100}
                          step={1000}
                          value={targetEhp}
                          onChange={(e) =>
                            setTargetEhp(Math.max(100, Number(e.target.value) || 1000))
                          }
                        />
                      </label>
                      <label className="graph-param">
                        <span className="muted">Target Tank (EHP/s)</span>
                        <input
                          type="number"
                          className="graph-num-input mono"
                          min={0}
                          step={25}
                          value={targetTankEhps}
                          onChange={(e) =>
                            setTargetTankEhps(Math.max(0, Number(e.target.value) || 0))
                          }
                        />
                      </label>
                    </>
                  )}
                </div>

                <div className="graph-toggles">
                  <label className="graph-toggle">
                    <input
                      type="checkbox"
                      checked={applyFitEwar}
                      onChange={(e) => setApplyFitEwar(e.target.checked)}
                    />
                    <span>Apply Fit EWAR (Webs / Painters)</span>
                  </label>
                  <label className="graph-toggle">
                    <input
                      type="checkbox"
                      checked={includeReloads}
                      onChange={(e) => setIncludeReloads(e.target.checked)}
                    />
                    <span>Include Reloads</span>
                  </label>
                  <label className="graph-toggle">
                    <input
                      type="checkbox"
                      checked={useTargetResists}
                      onChange={(e) => setUseTargetResists(e.target.checked)}
                    />
                    <span>Apply Target Resists</span>
                  </label>
                  {(kind === 'AppliedDps' || kind === 'AppliedVolley') && (
                    <label className="graph-toggle">
                      <input
                        type="checkbox"
                        checked={showIdealRef}
                        onChange={(e) => setShowIdealRef(e.target.checked)}
                      />
                      <span>Ideal Ref Line</span>
                    </label>
                  )}
                </div>
              </div>
            )}
          </div>
        </div>

        <div className="modal-actions">
          <button type="button" className="tb-btn" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
