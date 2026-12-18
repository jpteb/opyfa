import React, { useEffect, useState } from 'react';
import type {
  FitState,
  FittedModule,
  ItemSummary,
  ModuleState,
  ShipStats,
  SlotType,
} from '../types';

interface CenterPaneProps {
  fit: FitState | null;
  stats: ShipStats | null;
  selectedModuleIndex: number | null;
  onSelectModule: (idx: number | null) => void;
  onCycleModuleState: (idx: number, shiftKey: boolean) => void;
  onSetModuleState: (idx: number, state: ModuleState) => void;
  onChangeModuleCharge: (idx: number, chargeId: number | null) => void;
  onChangeSpoolFactor: (idx: number, factor: number) => void;
  onSwapModuleVariant: (idx: number, newTypeId: number) => void;
  onDuplicateModule: (idx: number) => void;
  onRemoveModule: (idx: number) => void;
  onBrowseSlotInMarket: (slot: SlotType) => void;
  onOpenMutateModal: (idx: number) => void;
  onUpdateDroneActive: (idx: number, delta: number) => void;
  onRemoveDrone: (idx: number) => void;
  onToggleImplant: (idx: number) => void;
  onRemoveImplant: (idx: number) => void;
  onToggleBooster: (idx: number) => void;
  onRemoveBooster: (idx: number) => void;
  onDropItem: (item: ItemSummary) => void;
  getItemInfo: (typeId: number) => ItemSummary | null;
  getMetaVariants: (typeId: number) => ItemSummary[];
  getCompatibleCharges: (typeId: number) => ItemSummary[];
}

const RACKS: { slot: SlotType; label: string; short: string }[] = [
  { slot: 'High', label: 'High Slots', short: 'HI' },
  { slot: 'Mid', label: 'Medium Slots', short: 'MID' },
  { slot: 'Low', label: 'Low Slots', short: 'LOW' },
  { slot: 'Rig', label: 'Rig Slots', short: 'RIG' },
  { slot: 'Subsystem', label: 'Subsystems', short: 'SUB' },
];

function stateBadge(state: ModuleState): { label: string; cls: string } {
  switch (state) {
    case 'Offline':
      return { label: 'OFF', cls: 'st-off' };
    case 'Online':
      return { label: 'ON', cls: 'st-on' };
    case 'Active':
      return { label: 'ACT', cls: 'st-act' };
    case 'Overheated':
      return { label: 'HEAT', cls: 'st-heat' };
  }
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

export const CenterPane: React.FC<CenterPaneProps> = ({
  fit,
  stats,
  selectedModuleIndex,
  onSelectModule,
  onCycleModuleState,
  onSetModuleState,
  onChangeModuleCharge,
  onChangeSpoolFactor,
  onSwapModuleVariant,
  onDuplicateModule,
  onRemoveModule,
  onBrowseSlotInMarket,
  onOpenMutateModal,
  onUpdateDroneActive,
  onRemoveDrone,
  onToggleImplant,
  onRemoveImplant,
  onToggleBooster,
  onRemoveBooster,
  onDropItem,
  getItemInfo,
  getMetaVariants,
  getCompatibleCharges,
}) => {
  const [contextMenu, setContextMenu] = useState<
    | { kind: 'module'; x: number; y: number; moduleIndex: number }
    | { kind: 'empty'; x: number; y: number; slot: SlotType }
    | null
  >(null);
  const [mobileSheetIndex, setMobileSheetIndex] = useState<number | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);

  useEffect(() => {
    const close = () => setContextMenu(null);
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, []);

  if (!fit || !stats) {
    return (
      <main className="pane center-pane">
        <div className="empty-state">Select a fit or choose a ship hull to begin fitting.</div>
      </main>
    );
  }

  const slotLimitFor = (slot: SlotType): number => {
    switch (slot) {
      case 'High':
        return stats.fitting.high_slots_total;
      case 'Mid':
        return stats.fitting.mid_slots_total;
      case 'Low':
        return stats.fitting.low_slots_total;
      case 'Rig':
        return stats.fitting.rig_slots_total;
      case 'Subsystem':
        return stats.fitting.subsystem_slots_total;
      default:
        return 0;
    }
  };

  const renderContextContent = (modIndex: number, closeFn: () => void) => {
    const mod = fit.modules[modIndex];
    if (!mod) return null;
    const item = getItemInfo(mod.type_id);
    const variants = getMetaVariants(mod.type_id);
    return (
      <>
        <div className="ctx-header">{item?.name ?? `Unknown #${mod.type_id}`}</div>
        <div className="ctx-section">
          <span className="ctx-label">Module State</span>
          <div className="ctx-state-row">
            {(['Offline', 'Online', 'Active', 'Overheated'] as ModuleState[]).map((st) => (
              <button
                key={st}
                type="button"
                className={`ctx-pill ${mod.state === st ? 'active' : ''}`}
                disabled={
                  (st === 'Active' && !item?.is_active) ||
                  (st === 'Overheated' && !item?.is_overheatable)
                }
                onClick={() => {
                  onSetModuleState(modIndex, st);
                  closeFn();
                }}
              >
                {st}
              </button>
            ))}
          </div>
        </div>

        <div className="ctx-section">
          <span className="ctx-label">
            Variations ({variants.length})
          </span>
          {variants.length > 1 ? (
            <div className="ctx-variants-list">
              {variants.map((v) => (
                <button
                  key={v.type_id}
                  type="button"
                  className={`ctx-item ${v.type_id === mod.type_id ? 'current' : ''}`}
                  onClick={() => {
                    onSwapModuleVariant(modIndex, v.type_id);
                    closeFn();
                  }}
                >
                  <span className="ctx-variant-name">{v.name}</span>
                  <span className={`meta-chip ${metaBadgeClass(v.meta_group_name)}`}>
                    {v.meta_group_name === 'T1' && v.meta_level > 0
                      ? `M${v.meta_level}`
                      : v.meta_group_name}
                  </span>
                </button>
              ))}
            </div>
          ) : (
            <div className="ctx-empty muted">No alternate variations in active SDE</div>
          )}
        </div>

        <div className="ctx-section">
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              onDuplicateModule(modIndex);
              closeFn();
            }}
          >
            <span>Duplicate Module</span>
          </button>
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              onOpenMutateModal(modIndex);
              closeFn();
            }}
          >
            <span>Abyssal Mutaplasmid Sliders...</span>
          </button>
          <button
            type="button"
            className="ctx-item danger"
            onClick={() => {
              onRemoveModule(modIndex);
              closeFn();
            }}
          >
            <span>Remove Module (Del)</span>
          </button>
        </div>
      </>
    );
  };

  return (
    <main
      className={`pane center-pane ${isDragOver ? 'drag-over' : ''}`}
      onDragOver={(e) => {
        if (e.dataTransfer.types.includes('application/x-opyfa-item')) {
          e.preventDefault();
          e.dataTransfer.dropEffect = 'copy';
          setIsDragOver(true);
        }
      }}
      onDragLeave={() => setIsDragOver(false)}
      onDrop={(e) => {
        setIsDragOver(false);
        const raw = e.dataTransfer.getData('application/x-opyfa-item');
        if (raw) {
          e.preventDefault();
          try {
            const item = JSON.parse(raw) as ItemSummary;
            onDropItem(item);
          } catch {
            // ignore malformed drop
          }
        }
      }}
    >
      {stats.warnings.length > 0 && (
        <div className="warnings-strip" role="alert">
          {stats.warnings.map((w, i) => (
            <div
              key={i}
              className={`warning-chip ${w.kind === 'MissingType' || w.kind === 'MissingHull' ? 'warn-missing' : 'warn-over'}`}
            >
              {w.kind === 'MissingType' && `⚠ Unavailable in SDE: ${w.message}`}
              {w.kind === 'MissingHull' && `⚠ ${w.message}`}
              {w.kind === 'ResourceExceeded' &&
                `⚠ ${w.resource} exceeded (${w.used.toFixed(1)} / ${w.output.toFixed(1)})`}
            </div>
          ))}
        </div>
      )}

      <div className="fitting-table-wrap">
        <table className="fitting-table">
          <thead>
            <tr>
              <th className="col-state">State</th>
              <th className="col-name">Module / Charge</th>
              <th className="col-num">CPU</th>
              <th className="col-num">PG</th>
              <th className="col-num">DPS</th>
              <th className="col-act"></th>
            </tr>
          </thead>
          <tbody>
            {RACKS.map(({ slot, label, short }) => {
              const totalSlots = slotLimitFor(slot);
              const rackMods: { mod: FittedModule; idx: number }[] = [];
              fit.modules.forEach((mod, idx) => {
                if (mod.slot === slot) rackMods.push({ mod, idx });
              });

              if (slot === 'Subsystem' && totalSlots === 0 && rackMods.length === 0) {
                return null;
              }

              const emptyCount = Math.max(0, totalSlots - rackMods.length);
              const overSlots = rackMods.length > totalSlots && totalSlots > 0;

              return (
                <React.Fragment key={slot}>
                  <tr className="rack-header-row">
                    <td colSpan={6}>
                      <div className="rack-header-inner">
                        <span className={`slot-dot slot-${slot.toLowerCase()}`}>{short}</span>
                        <span className="rack-title">{label}</span>
                        <span className={`mono rack-count ${overSlots ? 'text-danger' : 'muted'}`}>
                          {rackMods.length} / {totalSlots}
                        </span>
                      </div>
                    </td>
                  </tr>

                  {rackMods.map(({ mod, idx }) => {
                    const info = getItemInfo(mod.type_id);
                    const mstat = stats.module_stats[idx];
                    const unavailable = mstat && !mstat.available;
                    const badge = stateBadge(mod.state);
                    const charges = info ? getCompatibleCharges(mod.type_id) : [];
                    const isSelected = selectedModuleIndex === idx;
                    const hasMutations =
                      mod.mutaplasmid_overrides &&
                      Object.keys(mod.mutaplasmid_overrides).length > 0;
                    const isSpoolWeapon = info?.group_id === 1986;

                    return (
                      <tr
                        key={`${slot}-${idx}`}
                        className={`mod-row ${isSelected ? 'selected' : ''} ${unavailable ? 'unavailable' : ''}`}
                        onClick={() => onSelectModule(idx)}
                        onContextMenu={(e) => {
                          e.preventDefault();
                          onSelectModule(idx);
                          setContextMenu({
                            kind: 'module',
                            x: Math.min(e.clientX, window.innerWidth - 290),
                            y: Math.min(e.clientY, window.innerHeight - 380),
                            moduleIndex: idx,
                          });
                        }}
                      >
                        <td className="col-state">
                          <button
                            type="button"
                            className={`state-btn ${badge.cls}`}
                            disabled={unavailable}
                            onClick={(e) => {
                              e.stopPropagation();
                              onCycleModuleState(idx, e.shiftKey);
                            }}
                            title="Click to cycle state · Shift+Click to toggle Overheat"
                          >
                            {unavailable ? 'N/A' : badge.label}
                          </button>
                        </td>
                        <td className="col-name">
                          <div className="mod-name-cell">
                            <span className="mod-title">
                              {info ? info.name : `Missing Type #${mod.type_id}`}
                              {info && info.meta_group_name !== 'T1' && (
                                <span
                                  className={`meta-chip ${metaBadgeClass(info.meta_group_name)}`}
                                >
                                  {info.meta_group_name}
                                </span>
                              )}
                              {hasMutations && (
                                <span
                                  className="abyssal-tag"
                                  title="Abyssal Mutaplasmid overrides active"
                                >
                                  ABYSS
                                </span>
                              )}
                            </span>

                            {charges.length > 0 && !unavailable && (
                              <select
                                className="charge-select"
                                value={mod.charge_type_id ?? ''}
                                onClick={(e) => e.stopPropagation()}
                                onChange={(e) =>
                                  onChangeModuleCharge(
                                    idx,
                                    e.target.value ? Number(e.target.value) : null,
                                  )
                                }
                                aria-label={`Charge for ${info?.name ?? mod.type_id}`}
                              >
                                <option value="">— No Charge —</option>
                                {charges.map((c) => (
                                  <option key={c.type_id} value={c.type_id}>
                                    {c.name}
                                  </option>
                                ))}
                              </select>
                            )}

                            {isSpoolWeapon && !unavailable && (
                              <div
                                className="spool-inline"
                                onClick={(e) => e.stopPropagation()}
                                title="Triglavian Disintegrator spool-up multiplier"
                              >
                                <span className="muted">Spool</span>
                                <input
                                  type="range"
                                  min={0}
                                  max={100}
                                  step={5}
                                  value={Math.round((mod.spool_factor ?? 0) * 100)}
                                  onChange={(e) =>
                                    onChangeSpoolFactor(idx, Number(e.target.value) / 100)
                                  }
                                />
                                <span className="mono">
                                  {Math.round((mod.spool_factor ?? 0) * 100)}%
                                </span>
                              </div>
                            )}
                          </div>
                        </td>
                        <td className="col-num mono">
                          {unavailable ? '—' : mstat?.cpu ? mstat.cpu.toFixed(1) : '·'}
                        </td>
                        <td className="col-num mono">
                          {unavailable ? '—' : mstat?.power ? mstat.power.toFixed(1) : '·'}
                        </td>
                        <td className="col-num mono">
                          {unavailable ? '—' : mstat?.dps ? mstat.dps.toFixed(1) : '·'}
                        </td>
                        <td className="col-act">
                          <button
                            type="button"
                            className="icon-btn"
                            title="Module options (variations / mutate / state)"
                            onClick={(e) => {
                              e.stopPropagation();
                              setMobileSheetIndex(idx);
                            }}
                          >
                            ⋯
                          </button>
                          <button
                            type="button"
                            className="icon-btn danger"
                            title="Remove module"
                            onClick={(e) => {
                              e.stopPropagation();
                              onRemoveModule(idx);
                            }}
                          >
                            ×
                          </button>
                        </td>
                      </tr>
                    );
                  })}

                  {Array.from({ length: emptyCount }).map((_, i) => (
                    <tr
                      key={`${slot}-empty-${i}`}
                      className="empty-slot-row"
                      onContextMenu={(e) => {
                        e.preventDefault();
                        setContextMenu({
                          kind: 'empty',
                          x: Math.min(e.clientX, window.innerWidth - 240),
                          y: Math.min(e.clientY, window.innerHeight - 100),
                          slot,
                        });
                      }}
                    >
                      <td className="col-state">
                        <span className="empty-dash">—</span>
                      </td>
                      <td colSpan={5} className="muted">
                        Empty {slot} Slot
                      </td>
                    </tr>
                  ))}
                </React.Fragment>
              );
            })}

            {/* Drones Section */}
            {(fit.drones.length > 0 || stats.drones.bay_total_m3 > 0) && (
              <>
                <tr className="rack-header-row">
                  <td colSpan={6}>
                    <div className="rack-header-inner">
                      <span className="slot-dot slot-drone">DRN</span>
                      <span className="rack-title">Drones</span>
                      <span className="mono muted">
                        {stats.drones.bandwidth_used}/{stats.drones.bandwidth_total} Mbit ·{' '}
                        {stats.drones.bay_used_m3}/{stats.drones.bay_total_m3} m³
                      </span>
                    </div>
                  </td>
                </tr>
                {fit.drones.map((d, idx) => {
                  const info = getItemInfo(d.type_id);
                  return (
                    <tr key={`drone-${idx}`} className="mod-row">
                      <td className="col-state">
                        <div className="drone-stepper">
                          <button
                            type="button"
                            className="step-btn"
                            onClick={() => onUpdateDroneActive(idx, -1)}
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
                          >
                            +
                          </button>
                        </div>
                      </td>
                      <td className="col-name" colSpan={4}>
                        {info?.name ?? `Drone #${d.type_id}`}
                      </td>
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
              </>
            )}

            {/* Implants & Boosters */}
            {(fit.implants.length > 0 || fit.boosters.length > 0) && (
              <>
                <tr className="rack-header-row">
                  <td colSpan={6}>
                    <div className="rack-header-inner">
                      <span className="slot-dot slot-implant">AUG</span>
                      <span className="rack-title">Implants &amp; Boosters</span>
                    </div>
                  </td>
                </tr>
                {fit.implants.map((imp, idx) => {
                  const info = getItemInfo(imp.type_id);
                  return (
                    <tr key={`imp-${idx}`} className="mod-row">
                      <td className="col-state">
                        <button
                          type="button"
                          className={`state-btn ${imp.active ? 'st-on' : 'st-off'}`}
                          onClick={() => onToggleImplant(idx)}
                        >
                          {imp.active ? 'ON' : 'OFF'}
                        </button>
                      </td>
                      <td className="col-name" colSpan={4}>
                        {info?.name ?? `Implant #${imp.type_id}`}
                      </td>
                      <td className="col-act">
                        <button
                          type="button"
                          className="icon-btn danger"
                          onClick={() => onRemoveImplant(idx)}
                        >
                          ×
                        </button>
                      </td>
                    </tr>
                  );
                })}
                {fit.boosters.map((bst, idx) => {
                  const info = getItemInfo(bst.type_id);
                  return (
                    <tr key={`bst-${idx}`} className="mod-row">
                      <td className="col-state">
                        <button
                          type="button"
                          className={`state-btn ${bst.active ? 'st-act' : 'st-off'}`}
                          onClick={() => onToggleBooster(idx)}
                        >
                          {bst.active ? 'ACT' : 'OFF'}
                        </button>
                      </td>
                      <td className="col-name" colSpan={4}>
                        {info?.name ?? `Booster #${bst.type_id}`}
                      </td>
                      <td className="col-act">
                        <button
                          type="button"
                          className="icon-btn danger"
                          onClick={() => onRemoveBooster(idx)}
                        >
                          ×
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </>
            )}
          </tbody>
        </table>
      </div>

      <div className="center-footer-hints muted">
        <span>
          Click state to cycle · Shift+Click overheat · Right-click slot for Variations / Mutate / Duplicate · Del remove · Ctrl+C/V EFT
        </span>
      </div>

      {/* Desktop right-click context menu */}
      {contextMenu && (
        <div
          className="context-menu"
          style={{ left: contextMenu.x, top: contextMenu.y }}
          onClick={(e) => e.stopPropagation()}
        >
          {contextMenu.kind === 'module' ? (
            renderContextContent(contextMenu.moduleIndex, () => setContextMenu(null))
          ) : (
            <div className="ctx-section">
              <div className="ctx-header">Empty {contextMenu.slot} Slot</div>
              <button
                type="button"
                className="ctx-item"
                onClick={() => {
                  onBrowseSlotInMarket(contextMenu.slot);
                  setContextMenu(null);
                }}
              >
                <span>Browse {contextMenu.slot} Modules in Market →</span>
              </button>
            </div>
          )}
        </div>
      )}

      {/* Touch-friendly / ⋯ Action Sheet Drawer */}
      {mobileSheetIndex !== null && (
        <div className="sheet-backdrop" onClick={() => setMobileSheetIndex(null)}>
          <div className="bottom-sheet" onClick={(e) => e.stopPropagation()}>
            {renderContextContent(mobileSheetIndex, () => setMobileSheetIndex(null))}
          </div>
        </div>
      )}
    </main>
  );
};
