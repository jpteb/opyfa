import React, { useEffect, useState } from 'react';
import { formatIsk } from '../esi/marketPrices';
import type {
  AdditionsTab,
  FitState,
  GroupedCharges,
  ImplantSetFamily,
  ItemSummary,
  ShipStats,
} from '../types';

export interface AdditionsPaneProps {
  fit: FitState;
  stats: ShipStats;
  libraryFits: FitState[];
  implantSets: ImplantSetFamily[];
  getShipName: (typeId: number) => string;
  onOpenFitInTab: (fitId: string) => void;
  activeTab: AdditionsTab;
  collapsed: boolean;
  height: number;
  onChangeTab: (tab: AdditionsTab) => void;
  onToggleCollapsed: () => void;
  onResizeStart: (e: React.MouseEvent) => void;
  // Drones
  onToggleDroneStackActive: (idx: number) => void;
  onUpdateDroneActive: (idx: number, delta: number) => void;
  onUpdateDroneQty: (idx: number, delta: number) => void;
  onSwapDroneVariant: (idx: number, newTypeId: number) => void;
  onDuplicateDrone: (idx: number) => void;
  onRemoveDrone: (idx: number) => void;
  // Fighters
  onUpdateFighterActive: (idx: number, delta: number) => void;
  onUpdateFighterQty: (idx: number, delta: number) => void;
  onRemoveFighter: (idx: number) => void;
  // Cargo
  onAddCargoItem: (typeId: number, qty?: number) => void;
  onUpdateCargoQty: (idx: number, qty: number) => void;
  onRemoveCargo: (idx: number) => void;
  // Implants & Boosters
  onToggleImplant: (idx: number) => void;
  onSwapImplantVariant: (idx: number, newTypeId: number) => void;
  onApplyImplantSet: (family: string, grade: string, implantTypeIds: number[]) => void;
  onClearImplants: () => void;
  onRemoveImplant: (idx: number) => void;
  onToggleBooster: (idx: number) => void;
  onRemoveBooster: (idx: number) => void;
  // Projected Saved Fits
  onAddProjectedFit: (sourceFitId: string) => void;
  onToggleProjectedFit: (idx: number) => void;
  onUpdateProjectedFitCount: (idx: number, delta: number) => void;
  onRemoveProjectedFit: (idx: number) => void;
  // Standalone Projected Modules
  onAddProjected: (typeId: number, defaultChargeId?: number | null) => void;
  onToggleProjected: (idx: number) => void;
  onUpdateProjectedCount: (idx: number, delta: number) => void;
  onChangeProjectedCharge: (idx: number, chargeId: number | null) => void;
  onRemoveProjected: (idx: number) => void;
  // Command Saved Fits
  onAddCommandFit: (sourceFitId: string) => void;
  onToggleCommandFit: (idx: number) => void;
  onRemoveCommandFit: (idx: number) => void;
  // Standalone Command Bursts
  onAddCommandBurst: (typeId: number, defaultChargeId?: number | null) => void;
  onToggleCommandBurst: (idx: number) => void;
  onChangeCommandCharge: (idx: number, chargeId: number | null) => void;
  onRemoveCommandBurst: (idx: number) => void;
  // Notes
  onChangeNotes: (notes: string) => void;
  // Drop & Lookups
  onDropItemToAdditions: (item: ItemSummary, activeTab: AdditionsTab) => void;
  getItemInfo: (typeId: number) => ItemSummary | null;
  getMetaVariants: (typeId: number) => ItemSummary[];
  getGroupedCharges: (typeId: number) => GroupedCharges;
  getPrice: (typeId: number) => number | undefined;
  searchItems: (query: string) => ItemSummary[];
}

interface AnchorRect {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

function placeSubmenu(
  anchor: AnchorRect,
  width: number,
  estimatedHeight: number,
): { left: number; top: number } {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  let left = anchor.right - 2;
  if (left + width > vw - 8) {
    left = Math.max(8, anchor.left - width + 2);
  }
  const top = Math.max(8, Math.min(anchor.top - 4, vh - Math.min(estimatedHeight, vh - 16) - 8));
  return { left, top };
}

function metaBadgeClass(metaGroup: string): string {
  switch (metaGroup) {
    case 'T2':
      return 'meta-t2';
    case 'Faction':
      return 'meta-faction';
    case 'Deadspace':
      return 'meta-deadspace';
    case 'Officer':
      return 'meta-officer';
    case 'Storyline':
      return 'meta-storyline';
    case 'T3':
      return 'meta-t3';
    default:
      return 'meta-t1';
  }
}

function fmtVol(v: number): string {
  if (v === 0) return '0 m³';
  if (v < 1) return `${Number(v.toFixed(2))} m³`;
  if (v < 100) return `${Number(v.toFixed(1))} m³`;
  return `${Math.round(v).toLocaleString()} m³`;
}

// Common EVE Tranquility presets for 1-click standalone Projected & Command Burst testing
const PROJECTED_PRESETS = [
  { label: '+ Web II', typeId: 527 }, // Stasis Webifier II
  { label: '+ Target Painter II', typeId: 19806 }, // Target Painter II
  { label: '+ Remote Armor Rep II', typeId: 26914 }, // Large Remote Armor Repairer II
  { label: '+ Remote Shield Boost II', typeId: 3608 }, // Large Remote Shield Booster II
  { label: '+ Heavy Neut II', typeId: 12271 }, // Heavy Energy Neutralizer II
];

const COMMAND_PRESETS = [
  { label: '+ Shield Burst', typeId: 43555, chargeId: 42695 }, // Shield Command Burst II + Shield Harmonizing
  { label: '+ Armor Burst', typeId: 43552, chargeId: 42832 }, // Armor Command Burst II + Armor Energizing
  { label: '+ Skirmish Burst', typeId: 43556, chargeId: 42840 }, // Skirmish Command Burst II + Rapid Deployment
  { label: '+ Info Burst', typeId: 43554, chargeId: 42835 }, // Information Command Burst II + Sensor Optimization
];

// EVE Command Burst group IDs (1770 = Command Burst)
const COMMAND_BURST_GROUP_ID = 1770;

export const AdditionsPane: React.FC<AdditionsPaneProps> = ({
  fit,
  stats,
  libraryFits,
  implantSets,
  getShipName,
  onOpenFitInTab,
  activeTab,
  collapsed,
  height,
  onChangeTab,
  onToggleCollapsed,
  onResizeStart,
  onToggleDroneStackActive,
  onUpdateDroneActive,
  onUpdateDroneQty,
  onSwapDroneVariant,
  onDuplicateDrone,
  onRemoveDrone,
  onUpdateFighterActive,
  onUpdateFighterQty,
  onRemoveFighter,
  onAddCargoItem,
  onUpdateCargoQty,
  onRemoveCargo,
  onToggleImplant,
  onSwapImplantVariant,
  onApplyImplantSet,
  onClearImplants,
  onRemoveImplant,
  onToggleBooster,
  onRemoveBooster,
  onAddProjectedFit,
  onToggleProjectedFit,
  onUpdateProjectedFitCount,
  onRemoveProjectedFit,
  onAddProjected,
  onToggleProjected,
  onUpdateProjectedCount,
  onChangeProjectedCharge,
  onRemoveProjected,
  onAddCommandFit,
  onToggleCommandFit,
  onRemoveCommandFit,
  onAddCommandBurst,
  onToggleCommandBurst,
  onChangeCommandCharge,
  onRemoveCommandBurst,
  onChangeNotes,
  onDropItemToAdditions,
  getItemInfo,
  getMetaVariants,
  getGroupedCharges,
  getPrice,
  searchItems,
}) => {
  const [isDragOver, setIsDragOver] = useState(false);
  const [quickQuery, setQuickQuery] = useState('');
  const [selectedProjectedFitId, setSelectedProjectedFitId] = useState('');
  const [selectedCommandFitId, setSelectedCommandFitId] = useState('');
  const [ctxMenu, setCtxMenu] = useState<
    | { kind: 'drone'; x: number; y: number; index: number }
    | { kind: 'implant'; x: number; y: number; index: number }
    | { kind: 'implant-empty'; x: number; y: number }
    | null
  >(null);
  const [subMenu, setSubMenu] = useState<
    | { kind: 'drone-variations' | 'implant-variations' | 'implant-sets'; anchor: AnchorRect }
    | null
  >(null);
  const [implantGradeSub, setImplantGradeSub] = useState<
    { familyIndex: number; anchor: AnchorRect } | null
  >(null);

  const closeCtx = () => {
    setCtxMenu(null);
    setSubMenu(null);
    setImplantGradeSub(null);
  };

  useEffect(() => {
    const close = () => {
      setCtxMenu(null);
      setSubMenu(null);
      setImplantGradeSub(null);
    };
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, []);

  const toAnchor = (el: HTMLElement): AnchorRect => {
    const r = el.getBoundingClientRect();
    return { left: r.left, right: r.right, top: r.top, bottom: r.bottom };
  };

  const fighters = fit.fighters ?? [];
  const projected = fit.projected ?? [];
  const projectedFits = fit.projected_fits ?? [];
  const commandBursts = fit.command_bursts ?? [];
  const commandFits = fit.command_fits ?? [];
  const notes = fit.notes ?? '';

  const otherFits = libraryFits.filter((f) => f.id !== fit.id);
  const fitById = new Map(libraryFits.map((f) => [f.id, f]));

  const isCommandFitCandidate = (candidate: FitState) =>
    candidate.modules.some((m) => getItemInfo(m.type_id)?.group_id === COMMAND_BURST_GROUP_ID);

  const commandCandidates = otherFits.filter(isCommandFitCandidate);
  const nonCommandCandidates = otherFits.filter((f) => !isCommandFitCandidate(f));

  const effectiveProjectedFitId =
    selectedProjectedFitId && otherFits.some((f) => f.id === selectedProjectedFitId)
      ? selectedProjectedFitId
      : (otherFits[0]?.id ?? '');

  const effectiveCommandFitId =
    selectedCommandFitId && otherFits.some((f) => f.id === selectedCommandFitId)
      ? selectedCommandFitId
      : (commandCandidates[0]?.id ?? otherFits[0]?.id ?? '');

  const summarizeCommandFit = (src: FitState): string => {
    const bursts = src.modules.filter(
      (m) =>
        (m.state === 'Active' || m.state === 'Overheated') &&
        getItemInfo(m.type_id)?.group_id === COMMAND_BURST_GROUP_ID,
    );
    if (bursts.length === 0) return 'No active Command Bursts fitted';
    const parts = bursts.map((m) => {
      const ch = m.charge_type_id ? getItemInfo(m.charge_type_id)?.name : null;
      return ch ? ch.replace(/ Charge$/, '') : (getItemInfo(m.type_id)?.name ?? `Burst #${m.type_id}`);
    });
    const hasMindlink = src.implants.some(
      (imp) => imp.active && (getItemInfo(imp.type_id)?.name ?? '').includes('Mindlink'),
    );
    return `${parts.join(' · ')}${hasMindlink ? ' · Mindlink' : ''}`;
  };

  const summarizeProjectedFit = (src: FitState): string => {
    const activeMods = src.modules.filter((m) => {
      if (m.state !== 'Active' && m.state !== 'Overheated') return false;
      const info = getItemInfo(m.type_id);
      if (!info) return false;
      if (info.uses_turret_hardpoint || info.uses_launcher_hardpoint) return false;
      return (
        info.slot === 'High' ||
        info.slot === 'Mid'
      ) && !info.name.includes('Afterburner') && !info.name.includes('Microwarpdrive') && !info.name.includes('Shield Hardener') && !info.name.includes('Shield Booster') && !info.name.includes('Command Burst');
    });
    if (activeMods.length === 0) return 'Uses active targeted modules on this fit';
    const counts = new Map<string, number>();
    for (const m of activeMods) {
      const n = getItemInfo(m.type_id)?.name ?? `#${m.type_id}`;
      counts.set(n, (counts.get(n) ?? 0) + 1);
    }
    return Array.from(counts.entries())
      .slice(0, 3)
      .map(([n, c]) => (c > 1 ? `${c}× ${n}` : n))
      .join(' · ');
  };

  const tabs: { id: AdditionsTab; label: string; count?: number; dot?: boolean }[] = [
    { id: 'drones', label: 'Drones', count: fit.drones.length },
    { id: 'fighters', label: 'Fighters', count: fighters.length },
    { id: 'cargo', label: 'Cargo', count: fit.cargo.length },
    { id: 'implants', label: 'Implants', count: fit.implants.length },
    { id: 'boosters', label: 'Boosters', count: fit.boosters.length },
    { id: 'projected', label: 'Projected', count: projectedFits.length + projected.length },
    { id: 'command', label: 'Command', count: commandFits.length + commandBursts.length },
    { id: 'notes', label: 'Notes', dot: notes.trim().length > 0 },
  ];

  const quickResults =
    quickQuery.trim().length >= 2 &&
    (activeTab === 'cargo' || activeTab === 'projected' || activeTab === 'command')
      ? searchItems(quickQuery).slice(0, 8)
      : [];

  const renderChargeSelect = (
    modTypeId: number,
    chargeTypeId: number | null | undefined,
    onChange: (cid: number | null) => void,
    ariaLabel: string,
  ) => {
    const grouped = getGroupedCharges(modTypeId);
    if (grouped.groups.length === 0) return null;
    return (
      <select
        className="charge-select"
        value={chargeTypeId ?? ''}
        onChange={(e) => onChange(e.target.value ? Number(e.target.value) : null)}
        aria-label={ariaLabel}
      >
        <option value="">— No Charge —</option>
        {grouped.groups.map((grp) =>
          grp.variants.length === 1 ? (
            <option key={grp.variants[0].type_id} value={grp.variants[0].type_id}>
              {grp.variants[0].name}
            </option>
          ) : (
            <optgroup key={grp.label} label={grp.label}>
              {grp.variants.map((c) => (
                <option key={c.type_id} value={c.type_id}>
                  {c.name}
                </option>
              ))}
            </optgroup>
          ),
        )}
      </select>
    );
  };

  const renderSummaryMetric = () => {
    switch (activeTab) {
      case 'drones': {
        const bwOver = stats.drones.bandwidth_used > stats.drones.bandwidth_total + 1e-6;
        const bayOver = stats.drones.bay_used_m3 > stats.drones.bay_total_m3 + 1e-6;
        return (
          <span className="additions-metric mono">
            <span className={bwOver ? 'text-danger' : 'muted'}>
              BW {stats.drones.bandwidth_used}/{stats.drones.bandwidth_total} Mbit
            </span>
            <span className="muted">·</span>
            <span className={bayOver ? 'text-danger' : 'muted'}>
              Bay {fmtVol(stats.drones.bay_used_m3)}/{fmtVol(stats.drones.bay_total_m3)}
            </span>
            <span className="muted">·</span>
            <span className="muted">
              Active {stats.drones.active_drones}/{stats.drones.max_active_drones}
            </span>
          </span>
        );
      }
      case 'fighters': {
        const tubesOver = stats.drones.fighter_tubes_used > stats.drones.fighter_tubes_total;
        const bayOver =
          stats.drones.fighter_bay_used_m3 > stats.drones.fighter_bay_total_m3 + 1e-6;
        return (
          <span className="additions-metric mono">
            <span className={tubesOver ? 'text-danger' : 'muted'}>
              Tubes {stats.drones.fighter_tubes_used}/{stats.drones.fighter_tubes_total}
            </span>
            <span className="muted">·</span>
            <span className={bayOver ? 'text-danger' : 'muted'}>
              Bay {fmtVol(stats.drones.fighter_bay_used_m3)}/
              {fmtVol(stats.drones.fighter_bay_total_m3)}
            </span>
          </span>
        );
      }
      case 'cargo': {
        const over = stats.drones.cargo_used_m3 > stats.drones.cargo_total_m3 + 1e-6;
        return (
          <span className={`additions-metric mono ${over ? 'text-danger' : 'muted'}`}>
            Cargo {fmtVol(stats.drones.cargo_used_m3)} / {fmtVol(stats.drones.cargo_total_m3)}
          </span>
        );
      }
      case 'implants':
        return (
          <span className="additions-metric mono muted">
            {fit.implants.filter((i) => i.active).length} / {fit.implants.length} active
          </span>
        );
      case 'boosters':
        return (
          <span className="additions-metric mono muted">
            {fit.boosters.filter((b) => b.active).length} / {fit.boosters.length} active
          </span>
        );
      case 'projected': {
        const activeFits = projectedFits.filter((p) => p.active).length;
        const activeMods = projected.filter((p) => p.active).length;
        return (
          <span className="additions-metric mono muted">
            {activeFits} {activeFits === 1 ? 'fit' : 'fits'}
            {activeMods > 0 ? ` · ${activeMods} mod${activeMods === 1 ? '' : 's'}` : ''} active
          </span>
        );
      }
      case 'command': {
        const activeFits = commandFits.filter((c) => c.active).length;
        const activeBursts = commandBursts.filter((c) => c.active).length;
        return (
          <span className="additions-metric mono muted">
            {activeFits} command {activeFits === 1 ? 'fit' : 'fits'}
            {activeBursts > 0 ? ` · ${activeBursts} bare burst${activeBursts === 1 ? '' : 's'}` : ''} active
          </span>
        );
      }
      case 'notes':
        return <span className="additions-metric mono muted">{notes.length} chars</span>;
    }
  };

  return (
    <section
      className={`additions-pane ${collapsed ? 'collapsed' : ''} ${isDragOver ? 'drag-over' : ''}`}
      style={collapsed ? undefined : { height }}
      aria-label="Fit Additions"
      onDragOver={(e) => {
        if (e.dataTransfer.types.includes('application/x-opyfa-item')) {
          e.preventDefault();
          e.stopPropagation();
          e.dataTransfer.dropEffect = 'copy';
          setIsDragOver(true);
        }
      }}
      onDragLeave={() => setIsDragOver(false)}
      onDrop={(e) => {
        const raw = e.dataTransfer.getData('application/x-opyfa-item');
        if (raw) {
          e.preventDefault();
          e.stopPropagation();
          setIsDragOver(false);
          try {
            const item = JSON.parse(raw) as ItemSummary;
            onDropItemToAdditions(item, activeTab);
          } catch {
            // ignore malformed drop
          }
        }
      }}
    >
      {!collapsed && (
        <div
          className="additions-resizer"
          onMouseDown={onResizeStart}
          role="separator"
          aria-orientation="horizontal"
          title="Drag to resize Additions panel"
        />
      )}

      <div className="additions-header">
        <button
          id="btn-toggle-additions"
          type="button"
          className="additions-toggle"
          onClick={onToggleCollapsed}
          aria-expanded={!collapsed}
        >
          <span className="additions-caret">{collapsed ? '▸' : '▾'}</span>
          <span>Additions</span>
        </button>
        {renderSummaryMetric()}
      </div>

      {!collapsed && (
        <>
          <div className="additions-tabs" role="tablist">
            {tabs.map((t) => (
              <button
                key={t.id}
                id={`additions-tab-${t.id}`}
                type="button"
                role="tab"
                aria-selected={activeTab === t.id}
                className={`additions-tab ${activeTab === t.id ? 'active' : ''}`}
                onClick={() => {
                  onChangeTab(t.id);
                  setQuickQuery('');
                }}
              >
                {t.label}
                {t.count != null && t.count > 0 ? ` (${t.count})` : ''}
                {t.dot ? ' •' : ''}
              </button>
            ))}
          </div>

          <div className="additions-body">
            {/* DRONES TAB */}
            {activeTab === 'drones' && (
              fit.drones.length === 0 ? (
                <div className="additions-empty muted">
                  No drones in bay ({stats.drones.bandwidth_total} Mbit ·{' '}
                  {fmtVol(stats.drones.bay_total_m3)} bay). Add drones from Market → Drones or drag
                  them here.
                </div>
              ) : (
                <table className="additions-table">
                  <thead>
                    <tr>
                      <th className="col-state">State</th>
                      <th className="col-add-state">Active</th>
                      <th className="col-add-qty">Bay Qty</th>
                      <th>Drone</th>
                      <th className="col-num">BW</th>
                      <th className="col-num">Volume</th>
                      <th className="col-num">Price</th>
                      <th className="col-act"></th>
                    </tr>
                  </thead>
                  <tbody>
                    {fit.drones.map((d, idx) => {
                      const info = getItemInfo(d.type_id);
                      const unitVol = info?.volume ?? 0;
                      const totalVol = unitVol * d.quantity;
                      const stackPrice = (getPrice(d.type_id) ?? 0) * d.quantity;
                      const isActive = d.active_count > 0;
                      return (
                        <tr
                          key={`drone-${idx}`}
                          className="add-row"
                          onContextMenu={(e) => {
                            e.preventDefault();
                            setSubMenu(null);
                            setImplantGradeSub(null);
                            setCtxMenu({
                              kind: 'drone',
                              x: Math.max(8, Math.min(e.clientX, window.innerWidth - 230)),
                              y: Math.max(8, Math.min(e.clientY, window.innerHeight - 190)),
                              index: idx,
                            });
                          }}
                        >
                          <td className="col-state">
                            <button
                              type="button"
                              className={`state-btn ${isActive ? 'st-act' : 'st-off'}`}
                              onClick={() => onToggleDroneStackActive(idx)}
                              title={
                                isActive
                                  ? 'Click to recall this drone stack'
                                  : 'Click to activate this drone stack'
                              }
                            >
                              {isActive ? 'ACT' : 'OFF'}
                            </button>
                          </td>
                          <td className="col-add-state">
                            <div className="drone-stepper">
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateDroneActive(idx, -1)}
                                title="Recall 1 drone"
                              >
                                −
                              </button>
                              <span className="mono">
                                {d.active_count}/{d.quantity}
                              </span>
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateDroneActive(idx, 1)}
                                title="Launch 1 drone"
                              >
                                +
                              </button>
                            </div>
                          </td>
                          <td className="col-add-qty">
                            <div className="drone-stepper">
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateDroneQty(idx, -1)}
                                title="Remove 1 from bay"
                              >
                                −
                              </button>
                              <span className="mono">{d.quantity}x</span>
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateDroneQty(idx, 1)}
                                title="Add 1 to bay"
                              >
                                +
                              </button>
                            </div>
                          </td>
                          <td className="add-name" title="Right-click for Variations / Duplicate">
                            {info?.name ?? `Drone #${d.type_id}`}
                          </td>
                          <td className="col-num mono muted">
                            {info ? `${info.drone_bandwidth * d.active_count} Mbit` : '—'}
                          </td>
                          <td className="col-num mono muted">
                            {d.quantity > 1
                              ? `${fmtVol(unitVol)} (${fmtVol(totalVol)})`
                              : fmtVol(unitVol)}
                          </td>
                          <td className="col-num mono muted">{formatIsk(stackPrice)}</td>
                          <td className="col-act">
                            <button
                              type="button"
                              className="icon-btn danger"
                              onClick={() => onRemoveDrone(idx)}
                              title="Remove drone stack"
                            >
                              ×
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              )
            )}

            {/* FIGHTERS TAB */}
            {activeTab === 'fighters' && (
              fighters.length === 0 ? (
                <div className="additions-empty muted">
                  {stats.drones.fighter_tubes_total > 0
                    ? `No fighter squadrons loaded (${stats.drones.fighter_tubes_total} tubes · ${fmtVol(stats.drones.fighter_bay_total_m3)} bay). Add fighters from Market → Drones → Fighters.`
                    : 'This hull has no fighter tubes. Switch to a Carrier or Supercarrier to launch fighter squadrons.'}
                </div>
              ) : (
                <table className="additions-table">
                  <thead>
                    <tr>
                      <th className="col-add-state">Active</th>
                      <th className="col-add-qty">Bay Qty</th>
                      <th>Fighter Squadron</th>
                      <th className="col-num">Volume</th>
                      <th className="col-act"></th>
                    </tr>
                  </thead>
                  <tbody>
                    {fighters.map((f, idx) => {
                      const info = getItemInfo(f.type_id);
                      const unitVol = info?.volume ?? 0;
                      const totalVol = unitVol * f.quantity;
                      return (
                        <tr key={`fighter-${idx}`} className="add-row">
                          <td className="col-add-state">
                            <div className="drone-stepper">
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateFighterActive(idx, -1)}
                              >
                                −
                              </button>
                              <span className="mono">
                                {f.active_count}/{f.quantity}
                              </span>
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateFighterActive(idx, 1)}
                              >
                                +
                              </button>
                            </div>
                          </td>
                          <td className="col-add-qty">
                            <div className="drone-stepper">
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateFighterQty(idx, -1)}
                              >
                                −
                              </button>
                              <span className="mono">{f.quantity}x</span>
                              <button
                                type="button"
                                className="step-btn"
                                onClick={() => onUpdateFighterQty(idx, 1)}
                              >
                                +
                              </button>
                            </div>
                          </td>
                          <td className="add-name">{info?.name ?? `Fighter #${f.type_id}`}</td>
                          <td className="col-num mono muted">
                            {f.quantity > 1
                              ? `${fmtVol(unitVol)} (${fmtVol(totalVol)})`
                              : fmtVol(unitVol)}
                          </td>
                          <td className="col-act">
                            <button
                              type="button"
                              className="icon-btn danger"
                              onClick={() => onRemoveFighter(idx)}
                              title="Remove fighter squadron"
                            >
                              ×
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              )
            )}

            {/* CARGO TAB */}
            {activeTab === 'cargo' && (
              <div className="additions-tab-stack">
                <div className="additions-quickbar">
                  <input
                    className="additions-search"
                    type="text"
                    value={quickQuery}
                    onChange={(e) => setQuickQuery(e.target.value)}
                    placeholder="Add item to cargo (e.g. Nanite Repair Paste, Navy Cap Booster 3200, Mobile Depot)..."
                  />
                  {quickResults.length > 0 && (
                    <div className="additions-quick-results">
                      {quickResults.map((item) => (
                        <button
                          key={item.type_id}
                          type="button"
                          className="quick-result-btn"
                          onClick={() => {
                            onAddCargoItem(item.type_id, 1);
                            setQuickQuery('');
                          }}
                        >
                          <span>{item.name}</span>
                          <span className="mono muted">{fmtVol(item.volume)}</span>
                        </button>
                      ))}
                    </div>
                  )}
                </div>

                {fit.cargo.length === 0 ? (
                  <div className="additions-empty muted">
                    Cargo hold is empty ({fmtVol(stats.drones.cargo_total_m3)} capacity). Search
                    above, click charges/deployables in Market, or drag any item here.
                  </div>
                ) : (
                  <table className="additions-table">
                    <thead>
                      <tr>
                        <th className="col-add-qty">Qty</th>
                        <th>Name</th>
                        <th className="col-num">Volume</th>
                        <th className="col-num">Price</th>
                        <th className="col-act"></th>
                      </tr>
                    </thead>
                    <tbody>
                      {fit.cargo.map((c, idx) => {
                        const info = getItemInfo(c.type_id);
                        const unitVol = info?.volume ?? 0;
                        const totalVol = unitVol * c.quantity;
                        const stackPrice = (getPrice(c.type_id) ?? 0) * c.quantity;
                        return (
                          <tr key={`cargo-${idx}`} className="add-row">
                            <td className="col-add-qty">
                              <input
                                type="number"
                                min={1}
                                max={999999}
                                className="cargo-qty-input mono"
                                value={c.quantity}
                                onChange={(e) => {
                                  const v = Math.max(1, Math.floor(Number(e.target.value) || 1));
                                  onUpdateCargoQty(idx, v);
                                }}
                                aria-label={`Quantity for ${info?.name ?? c.type_id}`}
                              />
                            </td>
                            <td className="add-name">
                              <span className="mono muted">{c.quantity}x </span>
                              {info?.name ?? `Item #${c.type_id}`}
                            </td>
                            <td className="col-num mono muted">
                              {c.quantity > 1
                                ? `${fmtVol(unitVol)} (${fmtVol(totalVol)})`
                                : fmtVol(unitVol)}
                            </td>
                            <td className="col-num mono muted">{formatIsk(stackPrice)}</td>
                            <td className="col-act">
                              <button
                                type="button"
                                className="icon-btn danger"
                                onClick={() => onRemoveCargo(idx)}
                                title="Remove from cargo"
                              >
                                ×
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                )}
              </div>
            )}

            {/* IMPLANTS TAB */}
            {activeTab === 'implants' && (
              <div
                className="additions-tab-stack"
                onContextMenu={(e) => {
                  e.preventDefault();
                  setSubMenu(null);
                  setImplantGradeSub(null);
                  setCtxMenu({
                    kind: 'implant-empty',
                    x: Math.max(8, Math.min(e.clientX, window.innerWidth - 230)),
                    y: Math.max(8, Math.min(e.clientY, window.innerHeight - 150)),
                  });
                }}
              >
                {fit.implants.length === 0 ? (
                  <div className="additions-empty muted">
                    No implants fitted. <strong>Right-click here</strong> to quick-add an Implant
                    Set (Asklepian, Crystal, Amulet, Snake, etc.), add from Market → Implants, or
                    sync your clone via ESI.
                  </div>
                ) : (
                  <table className="additions-table">
                    <thead>
                      <tr>
                        <th className="col-add-state">State</th>
                        <th className="col-add-slot">Slot</th>
                        <th>Implant</th>
                        <th className="col-num">Price</th>
                        <th className="col-act"></th>
                      </tr>
                    </thead>
                    <tbody>
                      {fit.implants.map((imp, idx) => {
                        const info = getItemInfo(imp.type_id);
                        const priceVal = getPrice(imp.type_id);
                        return (
                          <tr
                            key={`imp-${idx}`}
                            className="add-row"
                            onContextMenu={(e) => {
                              e.preventDefault();
                              e.stopPropagation();
                              setSubMenu(null);
                              setImplantGradeSub(null);
                              setCtxMenu({
                                kind: 'implant',
                                x: Math.max(8, Math.min(e.clientX, window.innerWidth - 230)),
                                y: Math.max(8, Math.min(e.clientY, window.innerHeight - 210)),
                                index: idx,
                              });
                            }}
                          >
                            <td className="col-add-state">
                              <button
                                type="button"
                                className={`state-btn ${imp.active ? 'st-on' : 'st-off'}`}
                                onClick={() => onToggleImplant(idx)}
                              >
                                {imp.active ? 'ON' : 'OFF'}
                              </button>
                            </td>
                            <td className="col-add-slot mono muted">
                              {info?.implant_slot ? `#${info.implant_slot}` : '—'}
                            </td>
                            <td
                              className="add-name"
                              title="Right-click for Variations / Add Implant Set"
                            >
                              {info?.name ?? `Implant #${imp.type_id}`}
                            </td>
                            <td
                              className="col-num mono muted"
                              title={
                                priceVal
                                  ? `${Math.round(priceVal).toLocaleString()} ISK`
                                  : undefined
                              }
                            >
                              {formatIsk(priceVal)}
                            </td>
                            <td className="col-act">
                              <button
                                type="button"
                                className="icon-btn danger"
                                onClick={() => onRemoveImplant(idx)}
                                title="Remove implant"
                              >
                                ×
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                )}
              </div>
            )}

            {/* BOOSTERS TAB */}
            {activeTab === 'boosters' && (
              fit.boosters.length === 0 ? (
                <div className="additions-empty muted">
                  No combat boosters active. Add boosters from Market → Implants &amp; Boosters →
                  Combat Boosters.
                </div>
              ) : (
                <table className="additions-table">
                  <thead>
                    <tr>
                      <th className="col-add-state">State</th>
                      <th className="col-add-slot">Slot</th>
                      <th>Booster</th>
                      <th className="col-act"></th>
                    </tr>
                  </thead>
                  <tbody>
                    {fit.boosters.map((bst, idx) => {
                      const info = getItemInfo(bst.type_id);
                      return (
                        <tr key={`bst-${idx}`} className="add-row">
                          <td className="col-add-state">
                            <button
                              type="button"
                              className={`state-btn ${bst.active ? 'st-act' : 'st-off'}`}
                              onClick={() => onToggleBooster(idx)}
                            >
                              {bst.active ? 'ACT' : 'OFF'}
                            </button>
                          </td>
                          <td className="col-add-slot mono muted">
                            {info?.booster_slot ? `#${info.booster_slot}` : '—'}
                          </td>
                          <td className="add-name">{info?.name ?? `Booster #${bst.type_id}`}</td>
                          <td className="col-act">
                            <button
                              type="button"
                              className="icon-btn danger"
                              onClick={() => onRemoveBooster(idx)}
                              title="Remove booster"
                            >
                              ×
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              )
            )}

            {/* PROJECTED TAB (Saved Fits primary + standalone modules secondary) */}
            {activeTab === 'projected' && (
              <div className="additions-tab-stack">
                <div className="additions-quickbar">
                  <div className="saved-fit-picker">
                    <span className="saved-fit-label">Project Saved Fit:</span>
                    <select
                      id="select-projected-fit"
                      className="saved-fit-select"
                      value={effectiveProjectedFitId}
                      onChange={(e) => setSelectedProjectedFitId(e.target.value)}
                      disabled={otherFits.length === 0}
                      aria-label="Choose saved fit to project"
                    >
                      {otherFits.length === 0 ? (
                        <option value="">No other saved fits</option>
                      ) : (
                        otherFits.map((f) => (
                          <option key={f.id} value={f.id}>
                            [{getShipName(f.ship_type_id)}] {f.name}
                          </option>
                        ))
                      )}
                    </select>
                    <button
                      id="btn-add-projected-fit"
                      type="button"
                      className="tb-btn tb-btn-accent"
                      disabled={!effectiveProjectedFitId}
                      onClick={() => {
                        if (effectiveProjectedFitId) onAddProjectedFit(effectiveProjectedFitId);
                      }}
                    >
                      + Project Fit
                    </button>
                  </div>

                  <details className="standalone-details">
                    <summary className="standalone-summary muted">
                      Or project standalone unbonused module ({PROJECTED_PRESETS.length} presets / search)
                    </summary>
                    <div className="standalone-body">
                      <div className="preset-row">
                        {PROJECTED_PRESETS.map((p) => (
                          <button
                            key={p.typeId}
                            type="button"
                            className="preset-chip"
                            onClick={() => onAddProjected(p.typeId)}
                          >
                            {p.label}
                          </button>
                        ))}
                      </div>
                      <input
                        className="additions-search"
                        type="text"
                        value={quickQuery}
                        onChange={(e) => setQuickQuery(e.target.value)}
                        placeholder="Search standalone module to project (unbonused)..."
                      />
                      {quickResults.length > 0 && (
                        <div className="additions-quick-results">
                          {quickResults.map((item) => (
                            <button
                              key={item.type_id}
                              type="button"
                              className="quick-result-btn"
                              onClick={() => {
                                onAddProjected(item.type_id);
                                setQuickQuery('');
                              }}
                            >
                              <span>{item.name}</span>
                              <span className="muted">{item.group_name}</span>
                            </button>
                          ))}
                        </div>
                      )}
                    </div>
                  </details>
                </div>

                {projectedFits.length === 0 && projected.length === 0 ? (
                  <div className="additions-empty muted">
                    No projected fits or effects. Pick a saved fit above (e.g. a Vindicator, Logi,
                    or EWAR ship) so its real hull, skill, rig, and implant bonuses apply!
                  </div>
                ) : (
                  <table className="additions-table">
                    <thead>
                      <tr>
                        <th className="col-add-state">State</th>
                        <th className="col-add-qty">Count</th>
                        <th>Projected Fit / Module</th>
                        <th className="col-act"></th>
                      </tr>
                    </thead>
                    <tbody>
                      {projectedFits.map((pf, idx) => {
                        const src = fitById.get(pf.fit_id);
                        return (
                          <tr key={`pfit-${pf.fit_id}-${idx}`} className="add-row">
                            <td className="col-add-state">
                              <button
                                type="button"
                                className={`state-btn ${pf.active ? 'st-act' : 'st-off'}`}
                                onClick={() => onToggleProjectedFit(idx)}
                              >
                                {pf.active ? 'ACT' : 'OFF'}
                              </button>
                            </td>
                            <td className="col-add-qty">
                              <div className="drone-stepper">
                                <button
                                  type="button"
                                  className="step-btn"
                                  onClick={() => onUpdateProjectedFitCount(idx, -1)}
                                >
                                  −
                                </button>
                                <span className="mono">{pf.count}×</span>
                                <button
                                  type="button"
                                  className="step-btn"
                                  onClick={() => onUpdateProjectedFitCount(idx, 1)}
                                >
                                  +
                                </button>
                              </div>
                            </td>
                            <td className="add-name">
                              {src ? (
                                <div className="saved-fit-row-info">
                                  <span className="saved-fit-title">
                                    <span className="saved-fit-badge">FIT</span>
                                    <strong>[{getShipName(src.ship_type_id)}]</strong> {src.name}
                                  </span>
                                  <span className="saved-fit-sub muted">
                                    {summarizeProjectedFit(src)}
                                  </span>
                                </div>
                              ) : (
                                <span className="text-danger">Missing fit ({pf.fit_id})</span>
                              )}
                            </td>
                            <td className="col-act">
                              {src && (
                                <button
                                  type="button"
                                  className="icon-btn"
                                  onClick={() => onOpenFitInTab(src.id)}
                                  title={`Open ${src.name} in tab`}
                                >
                                  ↗
                                </button>
                              )}
                              <button
                                type="button"
                                className="icon-btn danger"
                                onClick={() => onRemoveProjectedFit(idx)}
                                title="Remove projected fit"
                              >
                                ×
                              </button>
                            </td>
                          </tr>
                        );
                      })}

                      {projected.map((proj, idx) => {
                        const info = getItemInfo(proj.type_id);
                        return (
                          <tr key={`proj-${idx}`} className="add-row">
                            <td className="col-add-state">
                              <button
                                type="button"
                                className={`state-btn ${proj.active ? 'st-act' : 'st-off'}`}
                                onClick={() => onToggleProjected(idx)}
                              >
                                {proj.active ? 'ACT' : 'OFF'}
                              </button>
                            </td>
                            <td className="col-add-qty">
                              <div className="drone-stepper">
                                <button
                                  type="button"
                                  className="step-btn"
                                  onClick={() => onUpdateProjectedCount(idx, -1)}
                                >
                                  −
                                </button>
                                <span className="mono">{proj.count}×</span>
                                <button
                                  type="button"
                                  className="step-btn"
                                  onClick={() => onUpdateProjectedCount(idx, 1)}
                                >
                                  +
                                </button>
                              </div>
                            </td>
                            <td className="add-name">
                              <div className="add-name-stack">
                                <span>{info?.name ?? `Effect #${proj.type_id}`}</span>
                                <span className="unbonused-pill" title="Standalone module without ship/skill bonuses">
                                  unbonused
                                </span>
                                {renderChargeSelect(
                                  proj.type_id,
                                  proj.charge_type_id,
                                  (cid) => onChangeProjectedCharge(idx, cid),
                                  `Charge for projected ${info?.name ?? proj.type_id}`,
                                )}
                              </div>
                            </td>
                            <td className="col-act">
                              <button
                                type="button"
                                className="icon-btn danger"
                                onClick={() => onRemoveProjected(idx)}
                                title="Remove projected effect"
                              >
                                ×
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                )}
              </div>
            )}

            {/* COMMAND TAB (Saved Command Fits primary + standalone bursts secondary) */}
            {activeTab === 'command' && (
              <div className="additions-tab-stack">
                <div className="additions-quickbar">
                  <div className="saved-fit-picker">
                    <span className="saved-fit-label">Command Fit:</span>
                    <select
                      id="select-command-fit"
                      className="saved-fit-select"
                      value={effectiveCommandFitId}
                      onChange={(e) => setSelectedCommandFitId(e.target.value)}
                      disabled={otherFits.length === 0}
                      aria-label="Choose saved Command Ship fit"
                    >
                      {otherFits.length === 0 ? (
                        <option value="">No other saved fits</option>
                      ) : (
                        <>
                          {commandCandidates.length > 0 && (
                            <optgroup label="Fits with Command Bursts">
                              {commandCandidates.map((f) => (
                                <option key={f.id} value={f.id}>
                                  [{getShipName(f.ship_type_id)}] {f.name}
                                </option>
                              ))}
                            </optgroup>
                          )}
                          {nonCommandCandidates.length > 0 && (
                            <optgroup label="Other Saved Fits">
                              {nonCommandCandidates.map((f) => (
                                <option key={f.id} value={f.id}>
                                  [{getShipName(f.ship_type_id)}] {f.name}
                                </option>
                              ))}
                            </optgroup>
                          )}
                        </>
                      )}
                    </select>
                    <button
                      id="btn-add-command-fit"
                      type="button"
                      className="tb-btn tb-btn-accent"
                      disabled={!effectiveCommandFitId}
                      onClick={() => {
                        if (effectiveCommandFitId) onAddCommandFit(effectiveCommandFitId);
                      }}
                    >
                      + Add Command Fit
                    </button>
                  </div>

                  <details className="standalone-details">
                    <summary className="standalone-summary muted">
                      Or add standalone unbonused Command Burst ({COMMAND_PRESETS.length} presets / search)
                    </summary>
                    <div className="standalone-body">
                      <div className="preset-row">
                        {COMMAND_PRESETS.map((p) => (
                          <button
                            key={p.typeId}
                            type="button"
                            className="preset-chip"
                            onClick={() => onAddCommandBurst(p.typeId, p.chargeId)}
                          >
                            {p.label}
                          </button>
                        ))}
                      </div>
                      <input
                        className="additions-search"
                        type="text"
                        value={quickQuery}
                        onChange={(e) => setQuickQuery(e.target.value)}
                        placeholder="Search standalone Command Burst module (unbonused)..."
                      />
                      {quickResults.length > 0 && (
                        <div className="additions-quick-results">
                          {quickResults.map((item) => (
                            <button
                              key={item.type_id}
                              type="button"
                              className="quick-result-btn"
                              onClick={() => {
                                onAddCommandBurst(item.type_id);
                                setQuickQuery('');
                              }}
                            >
                              <span>{item.name}</span>
                              <span className="muted">{item.group_name}</span>
                            </button>
                          ))}
                        </div>
                      )}
                    </div>
                  </details>
                </div>

                {commandFits.length === 0 && commandBursts.length === 0 ? (
                  <div className="additions-empty muted">
                    No fleet Command fits applied. Select a saved Command Ship fit above (like{' '}
                    <strong>[Claymore] Shield/Skirmish Links</strong>) to apply real hull, Command
                    skill, rig, and Mindlink bonuses!
                  </div>
                ) : (
                  <table className="additions-table">
                    <thead>
                      <tr>
                        <th className="col-add-state">State</th>
                        <th>Command Fit / Active Links</th>
                        <th className="col-act"></th>
                      </tr>
                    </thead>
                    <tbody>
                      {commandFits.map((cf, idx) => {
                        const src = fitById.get(cf.fit_id);
                        return (
                          <tr key={`cfit-${cf.fit_id}-${idx}`} className="add-row">
                            <td className="col-add-state">
                              <button
                                type="button"
                                className={`state-btn ${cf.active ? 'st-act' : 'st-off'}`}
                                onClick={() => onToggleCommandFit(idx)}
                              >
                                {cf.active ? 'ACT' : 'OFF'}
                              </button>
                            </td>
                            <td className="add-name">
                              {src ? (
                                <div className="saved-fit-row-info">
                                  <span className="saved-fit-title">
                                    <span className="saved-fit-badge saved-fit-badge-cmd">CMD</span>
                                    <strong>[{getShipName(src.ship_type_id)}]</strong> {src.name}
                                  </span>
                                  <span className="saved-fit-sub muted">
                                    {summarizeCommandFit(src)}
                                  </span>
                                </div>
                              ) : (
                                <span className="text-danger">Missing fit ({cf.fit_id})</span>
                              )}
                            </td>
                            <td className="col-act">
                              {src && (
                                <button
                                  type="button"
                                  className="icon-btn"
                                  onClick={() => onOpenFitInTab(src.id)}
                                  title={`Open ${src.name} in tab`}
                                >
                                  ↗
                                </button>
                              )}
                              <button
                                type="button"
                                className="icon-btn danger"
                                onClick={() => onRemoveCommandFit(idx)}
                                title="Remove command fit"
                              >
                                ×
                              </button>
                            </td>
                          </tr>
                        );
                      })}

                      {commandBursts.map((cmd, idx) => {
                        const info = getItemInfo(cmd.type_id);
                        return (
                          <tr key={`cmd-${idx}`} className="add-row">
                            <td className="col-add-state">
                              <button
                                type="button"
                                className={`state-btn ${cmd.active ? 'st-act' : 'st-off'}`}
                                onClick={() => onToggleCommandBurst(idx)}
                              >
                                {cmd.active ? 'ACT' : 'OFF'}
                              </button>
                            </td>
                            <td className="add-name">
                              <div className="add-name-stack">
                                <span>{info?.name ?? `Burst #${cmd.type_id}`}</span>
                                <span className="unbonused-pill" title="Standalone burst without Command Ship hull or Mindlink bonuses">
                                  unbonused
                                </span>
                                {renderChargeSelect(
                                  cmd.type_id,
                                  cmd.charge_type_id,
                                  (cid) => onChangeCommandCharge(idx, cid),
                                  `Charge for ${info?.name ?? cmd.type_id}`,
                                )}
                              </div>
                            </td>
                            <td className="col-act">
                              <button
                                type="button"
                                className="icon-btn danger"
                                onClick={() => onRemoveCommandBurst(idx)}
                                title="Remove command burst"
                              >
                                ×
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                )}
              </div>
            )}

            {/* NOTES TAB */}
            {activeTab === 'notes' && (
              <div className="additions-notes-wrap">
                <textarea
                  className="additions-notes-textarea"
                  value={notes}
                  onChange={(e) => onChangeNotes(e.target.value)}
                  placeholder="Write fit notes, refit instructions, ammo matchups, or fleet doctrine reminders..."
                />
              </div>
            )}
          </div>
        </>
      )}

      {/* Right-click context menus for Drones & Implants */}
      {(() => {
        if (!ctxMenu) return null;

        if (ctxMenu.kind === 'drone') {
          const drone = fit.drones[ctxMenu.index];
          if (!drone) return null;
          const info = getItemInfo(drone.type_id);
          const variants = getMetaVariants(drone.type_id);
          const varPos =
            subMenu?.kind === 'drone-variations'
              ? placeSubmenu(subMenu.anchor, 255, Math.min(340, variants.length * 28 + 34))
              : null;

          return (
            <>
              <div
                className="context-menu"
                style={{ left: ctxMenu.x, top: ctxMenu.y }}
                onClick={(e) => e.stopPropagation()}
              >
                <div className="ctx-header">{info?.name ?? `Drone #${drone.type_id}`}</div>
                <div className="ctx-section">
                  <button
                    type="button"
                    className="ctx-item"
                    onMouseEnter={() => setSubMenu(null)}
                    onClick={() => {
                      onToggleDroneStackActive(ctxMenu.index);
                      closeCtx();
                    }}
                  >
                    <span>
                      {drone.active_count > 0 ? 'Deactivate Stack' : 'Activate Full Stack'}
                    </span>
                  </button>
                  {variants.length > 1 && (
                    <button
                      type="button"
                      className={`ctx-item ctx-has-sub ${subMenu?.kind === 'drone-variations' ? 'sub-open' : ''}`}
                      onMouseEnter={(e) =>
                        setSubMenu({ kind: 'drone-variations', anchor: toAnchor(e.currentTarget) })
                      }
                      onClick={(e) =>
                        setSubMenu({ kind: 'drone-variations', anchor: toAnchor(e.currentTarget) })
                      }
                    >
                      <span>Variations ({variants.length})</span>
                      <span className="ctx-arrow">▸</span>
                    </button>
                  )}
                  <button
                    type="button"
                    className="ctx-item"
                    onMouseEnter={() => setSubMenu(null)}
                    onClick={() => {
                      onDuplicateDrone(ctxMenu.index);
                      closeCtx();
                    }}
                  >
                    <span>Duplicate Stack</span>
                  </button>
                  <button
                    type="button"
                    className="ctx-item danger"
                    onMouseEnter={() => setSubMenu(null)}
                    onClick={() => {
                      onRemoveDrone(ctxMenu.index);
                      closeCtx();
                    }}
                  >
                    <span>Remove Drone Stack</span>
                  </button>
                </div>
              </div>

              {subMenu?.kind === 'drone-variations' && varPos && (
                <div
                  className="context-menu ctx-submenu"
                  style={{ left: varPos.left, top: varPos.top, width: 255 }}
                  onClick={(e) => e.stopPropagation()}
                >
                  <div className="ctx-label">Variations ({variants.length})</div>
                  <div className="ctx-variants-list ctx-variants-tall">
                    {variants.map((v) => (
                      <button
                        key={v.type_id}
                        type="button"
                        className={`ctx-item ${v.type_id === drone.type_id ? 'current' : ''}`}
                        onClick={() => {
                          onSwapDroneVariant(ctxMenu.index, v.type_id);
                          closeCtx();
                        }}
                      >
                        <span className="ctx-variant-name">{v.name}</span>
                        <span className={`meta-chip ${metaBadgeClass(v.meta_group_name)}`}>
                          {v.meta_group_name}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </>
          );
        }

        // Implant row or empty Implant area context menu
        const imp = ctxMenu.kind === 'implant' ? fit.implants[ctxMenu.index] : null;
        if (ctxMenu.kind === 'implant' && !imp) return null;
        const impInfo = imp ? getItemInfo(imp.type_id) : null;
        const impVariants = imp ? getMetaVariants(imp.type_id) : [];

        const impVarPos =
          subMenu?.kind === 'implant-variations'
            ? placeSubmenu(subMenu.anchor, 275, Math.min(340, impVariants.length * 28 + 34))
            : null;
        const setsPos =
          subMenu?.kind === 'implant-sets'
            ? placeSubmenu(subMenu.anchor, 210, Math.min(440, implantSets.length * 26 + 34))
            : null;
        const activeFamily =
          subMenu?.kind === 'implant-sets' && implantGradeSub
            ? (implantSets[implantGradeSub.familyIndex] ?? null)
            : null;
        const gradePos =
          activeFamily && implantGradeSub
            ? placeSubmenu(
                implantGradeSub.anchor,
                210,
                Math.min(200, activeFamily.grades.length * 30 + 34),
              )
            : null;

        return (
          <>
            <div
              className="context-menu"
              style={{ left: ctxMenu.x, top: ctxMenu.y }}
              onClick={(e) => e.stopPropagation()}
            >
              <div className="ctx-header">
                {imp ? (impInfo?.name ?? `Implant #${imp.type_id}`) : 'Implants'}
              </div>
              <div className="ctx-section">
                {imp && ctxMenu.kind === 'implant' && (
                  <button
                    type="button"
                    className="ctx-item"
                    onMouseEnter={() => {
                      setSubMenu(null);
                      setImplantGradeSub(null);
                    }}
                    onClick={() => {
                      onToggleImplant(ctxMenu.index);
                      closeCtx();
                    }}
                  >
                    <span>{imp.active ? 'Disable Implant' : 'Enable Implant'}</span>
                  </button>
                )}

                {imp && impVariants.length > 1 && (
                  <button
                    type="button"
                    className={`ctx-item ctx-has-sub ${subMenu?.kind === 'implant-variations' ? 'sub-open' : ''}`}
                    onMouseEnter={(e) => {
                      setSubMenu({ kind: 'implant-variations', anchor: toAnchor(e.currentTarget) });
                      setImplantGradeSub(null);
                    }}
                    onClick={(e) => {
                      setSubMenu({ kind: 'implant-variations', anchor: toAnchor(e.currentTarget) });
                      setImplantGradeSub(null);
                    }}
                  >
                    <span>Variations ({impVariants.length})</span>
                    <span className="ctx-arrow">▸</span>
                  </button>
                )}

                {implantSets.length > 0 && (
                  <button
                    type="button"
                    className={`ctx-item ctx-has-sub ${subMenu?.kind === 'implant-sets' ? 'sub-open' : ''}`}
                    onMouseEnter={(e) => {
                      setSubMenu({ kind: 'implant-sets', anchor: toAnchor(e.currentTarget) });
                      setImplantGradeSub(null);
                    }}
                    onClick={(e) => {
                      setSubMenu({ kind: 'implant-sets', anchor: toAnchor(e.currentTarget) });
                    }}
                  >
                    <span>Add Implant Set</span>
                    <span className="ctx-arrow">▸</span>
                  </button>
                )}

                {imp && ctxMenu.kind === 'implant' && (
                  <button
                    type="button"
                    className="ctx-item danger"
                    onMouseEnter={() => {
                      setSubMenu(null);
                      setImplantGradeSub(null);
                    }}
                    onClick={() => {
                      onRemoveImplant(ctxMenu.index);
                      closeCtx();
                    }}
                  >
                    <span>Remove Implant</span>
                  </button>
                )}

                {fit.implants.length > 0 && (
                  <button
                    type="button"
                    className="ctx-item danger"
                    onMouseEnter={() => {
                      setSubMenu(null);
                      setImplantGradeSub(null);
                    }}
                    onClick={() => {
                      onClearImplants();
                      closeCtx();
                    }}
                  >
                    <span>Clear All Implants</span>
                  </button>
                )}
              </div>
            </div>

            {/* Level-1 Submenu: Implant Variations */}
            {subMenu?.kind === 'implant-variations' && impVarPos && imp && ctxMenu.kind === 'implant' && (
              <div
                className="context-menu ctx-submenu"
                style={{ left: impVarPos.left, top: impVarPos.top, width: 275 }}
                onClick={(e) => e.stopPropagation()}
              >
                <div className="ctx-label">Variations ({impVariants.length})</div>
                <div className="ctx-variants-list ctx-variants-tall">
                  {impVariants.map((v) => (
                    <button
                      key={v.type_id}
                      type="button"
                      className={`ctx-item ${v.type_id === imp.type_id ? 'current' : ''}`}
                      onClick={() => {
                        onSwapImplantVariant(ctxMenu.index, v.type_id);
                        closeCtx();
                      }}
                    >
                      <span className="ctx-variant-name">{v.name}</span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {/* Level-1 Submenu: Implant Set Families */}
            {subMenu?.kind === 'implant-sets' && setsPos && (
              <div
                className="context-menu ctx-submenu"
                style={{ left: setsPos.left, top: setsPos.top, width: 210 }}
                onClick={(e) => e.stopPropagation()}
              >
                <div className="ctx-label">Implant Sets ({implantSets.length})</div>
                <div className="ctx-submenu-scroll">
                  {implantSets.map((fam, fIdx) => {
                    const isOpen = implantGradeSub?.familyIndex === fIdx;
                    return (
                      <button
                        key={fam.family}
                        type="button"
                        className={`ctx-item ctx-has-sub ${isOpen ? 'sub-open' : ''}`}
                        onMouseEnter={(e) =>
                          setImplantGradeSub({ familyIndex: fIdx, anchor: toAnchor(e.currentTarget) })
                        }
                        onClick={(e) =>
                          setImplantGradeSub({ familyIndex: fIdx, anchor: toAnchor(e.currentTarget) })
                        }
                      >
                        <span className="ctx-variant-name">{fam.family}</span>
                        <span className="ctx-arrow">▸</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {/* Level-2 Submenu: Available Grades for Selected Implant Set Family */}
            {activeFamily && gradePos && (
              <div
                className="context-menu ctx-submenu ctx-submenu-l2"
                style={{ left: gradePos.left, top: gradePos.top, width: 210 }}
                onClick={(e) => e.stopPropagation()}
              >
                <div className="ctx-label">{activeFamily.family}</div>
                <div className="ctx-submenu-scroll">
                  {activeFamily.grades.map((g) => (
                    <button
                      key={g.grade}
                      type="button"
                      className="ctx-item"
                      onClick={() => {
                        onApplyImplantSet(
                          activeFamily.family,
                          g.grade,
                          g.implants.map((x) => x.type_id),
                        );
                        closeCtx();
                      }}
                    >
                      <span>{g.grade}</span>
                      <span className="mono muted" style={{ fontSize: 10 }}>
                        {g.implants.length}×
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}
          </>
        );
      })()}
    </section>
  );
};
