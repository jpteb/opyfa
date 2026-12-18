import React, { useEffect, useMemo, useState } from 'react';
import type {
  ChargeGroup,
  FitState,
  FittedModule,
  GroupedCharges,
  ItemSummary,
  ModuleState,
  ShipStats,
  SlotType,
} from '../types';

interface CenterPaneProps {
  fit: FitState | null;
  stats: ShipStats | null;
  selectedModuleIndices: number[];
  onSelectModules: (indices: number[]) => void;
  onCycleModuleState: (idx: number, shiftKey: boolean) => void;
  onSetModulesState: (indices: number[], state: ModuleState) => void;
  onChangeModulesCharge: (indices: number[], chargeId: number | null) => void;
  onChangeSpoolFactor: (idx: number, factor: number) => void;
  onSwapModulesVariant: (indices: number[], newTypeId: number) => void;
  onDuplicateModule: (idx: number) => void;
  onFillWithModule: (idx: number) => void;
  onRemoveModules: (indices: number[]) => void;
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
  getGroupedCharges: (typeId: number) => GroupedCharges;
}

const RACKS: { slot: SlotType; label: string; short: string }[] = [
  { slot: 'High', label: 'High Slots', short: 'HI' },
  { slot: 'Mid', label: 'Medium Slots', short: 'MID' },
  { slot: 'Low', label: 'Low Slots', short: 'LOW' },
  { slot: 'Rig', label: 'Rig Slots', short: 'RIG' },
  { slot: 'Subsystem', label: 'Subsystems', short: 'SUB' },
];

interface AnchorRect {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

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

function placeSubmenu(anchor: AnchorRect, width: number, estimatedHeight: number): { left: number; top: number } {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  let left = anchor.right - 2;
  if (left + width > vw - 8) {
    left = Math.max(8, anchor.left - width + 2);
  }
  const top = Math.max(8, Math.min(anchor.top - 4, vh - Math.min(estimatedHeight, vh - 16) - 8));
  return { left, top };
}

export const CenterPane: React.FC<CenterPaneProps> = ({
  fit,
  stats,
  selectedModuleIndices,
  onSelectModules,
  onCycleModuleState,
  onSetModulesState,
  onChangeModulesCharge,
  onChangeSpoolFactor,
  onSwapModulesVariant,
  onDuplicateModule,
  onFillWithModule,
  onRemoveModules,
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
  getGroupedCharges,
}) => {
  const [selectionAnchor, setSelectionAnchor] = useState<number | null>(null);
  const [contextMenu, setContextMenu] = useState<
    | { kind: 'module'; x: number; y: number; moduleIndex: number; targetIndices: number[] }
    | { kind: 'empty'; x: number; y: number; slot: SlotType }
    | null
  >(null);
  const [activeSubmenu, setActiveSubmenu] = useState<
    { kind: 'charge' | 'variations'; anchor: AnchorRect } | null
  >(null);
  const [activeChargeSub, setActiveChargeSub] = useState<
    { groupIndex: number; anchor: AnchorRect } | null
  >(null);
  const [mobileSheetIndices, setMobileSheetIndices] = useState<number[] | null>(null);
  const [mobileExpandedGroup, setMobileExpandedGroup] = useState<number | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);

  const selectedSet = useMemo(() => new Set(selectedModuleIndices), [selectedModuleIndices]);

  // Modules ordered in visual rack order so Shift+Click selects a contiguous visible range
  const orderedModuleIndices = useMemo(() => {
    if (!fit) return [];
    const order: number[] = [];
    for (const { slot } of RACKS) {
      fit.modules.forEach((mod, idx) => {
        if (mod.slot === slot) order.push(idx);
      });
    }
    return order;
  }, [fit]);

  const closeContextMenu = () => {
    setContextMenu(null);
    setActiveSubmenu(null);
    setActiveChargeSub(null);
  };

  useEffect(() => {
    const close = () => {
      setContextMenu(null);
      setActiveSubmenu(null);
      setActiveChargeSub(null);
    };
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

  const handleRowClick = (idx: number, e: React.MouseEvent) => {
    if (e.shiftKey && selectionAnchor !== null) {
      const aPos = orderedModuleIndices.indexOf(selectionAnchor);
      const bPos = orderedModuleIndices.indexOf(idx);
      if (aPos >= 0 && bPos >= 0) {
        const [start, end] = aPos <= bPos ? [aPos, bPos] : [bPos, aPos];
        onSelectModules(orderedModuleIndices.slice(start, end + 1));
        return;
      }
    }
    if (e.ctrlKey || e.metaKey) {
      const next = selectedSet.has(idx)
        ? selectedModuleIndices.filter((i) => i !== idx)
        : [...selectedModuleIndices, idx];
      onSelectModules(next);
      setSelectionAnchor(idx);
      return;
    }
    onSelectModules([idx]);
    setSelectionAnchor(idx);
  };

  const handleRowContextMenu = (idx: number, e: React.MouseEvent) => {
    e.preventDefault();
    let targets: number[];
    if (selectedSet.has(idx) && selectedModuleIndices.length > 0) {
      targets = selectedModuleIndices;
    } else {
      targets = [idx];
      onSelectModules([idx]);
      setSelectionAnchor(idx);
    }
    setActiveSubmenu(null);
    setActiveChargeSub(null);
    setContextMenu({
      kind: 'module',
      x: Math.max(8, Math.min(e.clientX, window.innerWidth - 265)),
      y: Math.max(8, Math.min(e.clientY, window.innerHeight - 360)),
      moduleIndex: idx,
      targetIndices: targets,
    });
  };

  const getMenuContextData = (primaryIndex: number, targetIndices: number[]) => {
    const validTargets = targetIndices.filter((i) => i >= 0 && i < fit.modules.length);
    const primaryMod = fit.modules[primaryIndex] ?? fit.modules[validTargets[0]];
    if (!primaryMod) return null;

    const primaryInfo = getItemInfo(primaryMod.type_id);
    const targetMods = validTargets.map((i) => fit.modules[i]);
    const uniqueTypeIds = Array.from(new Set(targetMods.map((m) => m.type_id)));
    const allSameType = uniqueTypeIds.length === 1;

    // Find the best module for charge menu (prefer primary, else first selected with charges)
    let chargeSourceTypeId: number | null = null;
    let groupedCharges: GroupedCharges = { top_label: null, bottom_label: null, groups: [] };
    const primaryCharges = getGroupedCharges(primaryMod.type_id);
    if (primaryCharges.groups.length > 0) {
      chargeSourceTypeId = primaryMod.type_id;
      groupedCharges = primaryCharges;
    } else {
      for (const m of targetMods) {
        const g = getGroupedCharges(m.type_id);
        if (g.groups.length > 0) {
          chargeSourceTypeId = m.type_id;
          groupedCharges = g;
          break;
        }
      }
    }

    const variants = allSameType ? getMetaVariants(primaryMod.type_id) : [];
    const sameTypeIndices: number[] = [];
    fit.modules.forEach((m, i) => {
      if (m.type_id === primaryMod.type_id) sameTypeIndices.push(i);
    });

    const anyActiveCapable = targetMods.some((m) => getItemInfo(m.type_id)?.is_active);
    const anyOverheatCapable = targetMods.some((m) => getItemInfo(m.type_id)?.is_overheatable);
    const allSameState =
      targetMods.length > 0 && targetMods.every((m) => m.state === targetMods[0].state)
        ? targetMods[0].state
        : null;

    const loadedChargeIds = new Set(
      targetMods.map((m) => m.charge_type_id).filter((id): id is number => id != null),
    );

    const headerTitle =
      validTargets.length > 1
        ? allSameType
          ? `${validTargets.length}× ${primaryInfo?.name ?? `Module #${primaryMod.type_id}`}`
          : `${validTargets.length} Selected Modules`
        : (primaryInfo?.name ?? `Unknown #${primaryMod.type_id}`);

    return {
      validTargets,
      primaryMod,
      primaryInfo,
      allSameType,
      chargeSourceTypeId,
      groupedCharges,
      variants,
      sameTypeIndices,
      anyActiveCapable,
      anyOverheatCapable,
      allSameState,
      loadedChargeIds,
      headerTitle,
    };
  };

  // Render desktop cascading Pyfa-style context menu
  const renderDesktopContextMenu = () => {
    if (!contextMenu) return null;

    if (contextMenu.kind === 'empty') {
      return (
        <div
          className="context-menu"
          style={{ left: contextMenu.x, top: contextMenu.y }}
          onClick={(e) => e.stopPropagation()}
        >
          <div className="ctx-section">
            <div className="ctx-header">Empty {contextMenu.slot} Slot</div>
            <button
              type="button"
              className="ctx-item"
              onClick={() => {
                onBrowseSlotInMarket(contextMenu.slot);
                closeContextMenu();
              }}
            >
              <span>Browse {contextMenu.slot} Modules in Market →</span>
            </button>
          </div>
        </div>
      );
    }

    const data = getMenuContextData(contextMenu.moduleIndex, contextMenu.targetIndices);
    if (!data) return null;

    const {
      validTargets,
      primaryMod,
      primaryInfo,
      allSameType,
      groupedCharges,
      variants,
      sameTypeIndices,
      anyActiveCapable,
      anyOverheatCapable,
      allSameState,
      loadedChargeIds,
      headerTitle,
    } = data;

    const toAnchor = (el: HTMLElement): AnchorRect => {
      const r = el.getBoundingClientRect();
      return { left: r.left, right: r.right, top: r.top, bottom: r.bottom };
    };

    const chargeSubPos =
      activeSubmenu?.kind === 'charge'
        ? placeSubmenu(activeSubmenu.anchor, 245, Math.min(480, groupedCharges.groups.length * 28 + 90))
        : null;

    const varSubPos =
      activeSubmenu?.kind === 'variations'
        ? placeSubmenu(activeSubmenu.anchor, 275, Math.min(360, variants.length * 28 + 30))
        : null;

    const activeChargeGroup: ChargeGroup | null =
      activeSubmenu?.kind === 'charge' && activeChargeSub
        ? (groupedCharges.groups[activeChargeSub.groupIndex] ?? null)
        : null;

    const chargeLevel2Pos =
      activeChargeGroup && activeChargeSub
        ? placeSubmenu(
            activeChargeSub.anchor,
            265,
            Math.min(380, activeChargeGroup.variants.length * 28 + 70),
          )
        : null;

    return (
      <>
        {/* Main Context Menu */}
        <div
          className="context-menu"
          style={{ left: contextMenu.x, top: contextMenu.y }}
          onClick={(e) => e.stopPropagation()}
        >
          <div className="ctx-header">{headerTitle}</div>

          <div className="ctx-section">
            <span className="ctx-label">Module State</span>
            <div className="ctx-state-row">
              {(['Offline', 'Online', 'Active', 'Overheated'] as ModuleState[]).map((st) => (
                <button
                  key={st}
                  type="button"
                  className={`ctx-pill ${allSameState === st ? 'active' : ''}`}
                  disabled={
                    (st === 'Active' && !anyActiveCapable) ||
                    (st === 'Overheated' && !anyOverheatCapable)
                  }
                  onMouseEnter={() => {
                    setActiveSubmenu(null);
                    setActiveChargeSub(null);
                  }}
                  onClick={() => {
                    onSetModulesState(validTargets, st);
                    closeContextMenu();
                  }}
                >
                  {st}
                </button>
              ))}
            </div>
          </div>

          <div className="ctx-section">
            {groupedCharges.groups.length > 0 && (
              <button
                type="button"
                className={`ctx-item ctx-has-sub ${activeSubmenu?.kind === 'charge' ? 'sub-open' : ''}`}
                onMouseEnter={(e) => {
                  setActiveSubmenu({ kind: 'charge', anchor: toAnchor(e.currentTarget) });
                  setActiveChargeSub(null);
                }}
                onClick={(e) => {
                  setActiveSubmenu({ kind: 'charge', anchor: toAnchor(e.currentTarget) });
                }}
              >
                <span>
                  Charge{validTargets.length > 1 ? ` (${validTargets.length}×)` : ''}
                </span>
                <span className="ctx-arrow">▸</span>
              </button>
            )}

            {variants.length > 1 && (
              <button
                type="button"
                className={`ctx-item ctx-has-sub ${activeSubmenu?.kind === 'variations' ? 'sub-open' : ''}`}
                onMouseEnter={(e) => {
                  setActiveSubmenu({ kind: 'variations', anchor: toAnchor(e.currentTarget) });
                  setActiveChargeSub(null);
                }}
                onClick={(e) => {
                  setActiveSubmenu({ kind: 'variations', anchor: toAnchor(e.currentTarget) });
                }}
              >
                <span>Variations ({variants.length})</span>
                <span className="ctx-arrow">▸</span>
              </button>
            )}

            {sameTypeIndices.length > 1 &&
              (validTargets.length !== sameTypeIndices.length || !allSameType) && (
                <button
                  type="button"
                  className="ctx-item"
                  onMouseEnter={() => {
                    setActiveSubmenu(null);
                    setActiveChargeSub(null);
                  }}
                  onClick={() => {
                    onSelectModules(sameTypeIndices);
                    setSelectionAnchor(sameTypeIndices[0] ?? null);
                    closeContextMenu();
                  }}
                >
                  <span>
                    Select All {primaryInfo?.name ?? 'Same'} ({sameTypeIndices.length})
                  </span>
                </button>
              )}
          </div>

          <div className="ctx-section">
            <button
              type="button"
              className="ctx-item"
              onMouseEnter={() => {
                setActiveSubmenu(null);
                setActiveChargeSub(null);
              }}
              onClick={() => {
                onFillWithModule(contextMenu.moduleIndex);
                closeContextMenu();
              }}
            >
              <span>Fill With Module</span>
            </button>
            <button
              type="button"
              className="ctx-item"
              onMouseEnter={() => {
                setActiveSubmenu(null);
                setActiveChargeSub(null);
              }}
              onClick={() => {
                onDuplicateModule(contextMenu.moduleIndex);
                closeContextMenu();
              }}
            >
              <span>Duplicate Module</span>
            </button>
            {validTargets.length === 1 && (
              <button
                type="button"
                className="ctx-item"
                onMouseEnter={() => {
                  setActiveSubmenu(null);
                  setActiveChargeSub(null);
                }}
                onClick={() => {
                  onOpenMutateModal(contextMenu.moduleIndex);
                  closeContextMenu();
                }}
              >
                <span>Abyssal Mutaplasmid Sliders...</span>
              </button>
            )}
            <button
              type="button"
              className="ctx-item danger"
              onMouseEnter={() => {
                setActiveSubmenu(null);
                setActiveChargeSub(null);
              }}
              onClick={() => {
                onRemoveModules(validTargets);
                closeContextMenu();
              }}
            >
              <span>
                {validTargets.length > 1
                  ? `Remove ${validTargets.length} Modules (Del)`
                  : 'Remove Module (Del)'}
              </span>
            </button>
          </div>
        </div>

        {/* Level-1 Submenu: Pyfa Grouped Charges */}
        {activeSubmenu?.kind === 'charge' && chargeSubPos && (
          <div
            className="context-menu ctx-submenu"
            style={{ left: chargeSubPos.left, top: chargeSubPos.top }}
            onClick={(e) => e.stopPropagation()}
          >
            {groupedCharges.top_label && (
              <div className="ctx-range-divider">— {groupedCharges.top_label} —</div>
            )}
            <div className="ctx-submenu-scroll">
              {groupedCharges.groups.map((grp, gIdx) => {
                const hasSub = grp.variants.length > 1;
                const isGroupLoaded = grp.variants.some((v) => loadedChargeIds.has(v.type_id));
                const isSubOpen = activeChargeSub?.groupIndex === gIdx;
                return (
                  <button
                    key={grp.label}
                    type="button"
                    className={`ctx-item ${hasSub ? 'ctx-has-sub' : ''} ${isGroupLoaded ? 'current' : ''} ${isSubOpen ? 'sub-open' : ''}`}
                    onMouseEnter={(e) => {
                      if (hasSub) {
                        setActiveChargeSub({
                          groupIndex: gIdx,
                          anchor: toAnchor(e.currentTarget),
                        });
                      } else {
                        setActiveChargeSub(null);
                      }
                    }}
                    onClick={() => {
                      const targetCharge = grp.variants[0];
                      if (targetCharge) {
                        onChangeModulesCharge(validTargets, targetCharge.type_id);
                        closeContextMenu();
                      }
                    }}
                  >
                    <span className="ctx-variant-name">{grp.label}</span>
                    {hasSub ? (
                      <span className="ctx-arrow">▸</span>
                    ) : grp.variants[0]?.meta_group_name === 'T2' ? (
                      <span className="meta-chip meta-t2">T2</span>
                    ) : null}
                  </button>
                );
              })}
            </div>
            {groupedCharges.bottom_label && (
              <div className="ctx-range-divider">— {groupedCharges.bottom_label} —</div>
            )}
            <div className="ctx-divider-line" />
            <button
              type="button"
              className={`ctx-item ${loadedChargeIds.size === 0 ? 'current' : ''}`}
              onMouseEnter={() => setActiveChargeSub(null)}
              onClick={() => {
                onChangeModulesCharge(validTargets, null);
                closeContextMenu();
              }}
            >
              <span>Empty</span>
            </button>
          </div>
        )}

        {/* Level-2 Submenu: Charge Faction / Damage Variants */}
        {activeChargeGroup && chargeLevel2Pos && (
          <div
            className="context-menu ctx-submenu ctx-submenu-l2"
            style={{ left: chargeLevel2Pos.left, top: chargeLevel2Pos.top }}
            onClick={(e) => e.stopPropagation()}
          >
            {activeChargeGroup.sub_top_label && (
              <div className="ctx-range-divider">— {activeChargeGroup.sub_top_label} —</div>
            )}
            <div className="ctx-submenu-scroll">
              {activeChargeGroup.variants.map((v) => (
                <button
                  key={v.type_id}
                  type="button"
                  className={`ctx-item ${loadedChargeIds.has(v.type_id) ? 'current' : ''}`}
                  onClick={() => {
                    onChangeModulesCharge(validTargets, v.type_id);
                    closeContextMenu();
                  }}
                >
                  <span className="ctx-variant-name">{v.name}</span>
                  <span className={`meta-chip ${metaBadgeClass(v.meta_group_name)}`}>
                    {v.meta_group_name}
                  </span>
                </button>
              ))}
            </div>
            {activeChargeGroup.sub_bottom_label && (
              <div className="ctx-range-divider">— {activeChargeGroup.sub_bottom_label} —</div>
            )}
          </div>
        )}

        {/* Level-1 Submenu: Module Variations */}
        {activeSubmenu?.kind === 'variations' && varSubPos && (
          <div
            className="context-menu ctx-submenu"
            style={{ left: varSubPos.left, top: varSubPos.top, width: 275 }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="ctx-label">Variations ({variants.length})</div>
            <div className="ctx-variants-list ctx-variants-tall">
              {variants.map((v) => (
                <button
                  key={v.type_id}
                  type="button"
                  className={`ctx-item ${v.type_id === primaryMod.type_id ? 'current' : ''}`}
                  onClick={() => {
                    onSwapModulesVariant(validTargets, v.type_id);
                    closeContextMenu();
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
          </div>
        )}
      </>
    );
  };

  // Render mobile / touch drawer sheet (accordion-friendly equivalent)
  const renderMobileSheet = (indices: number[]) => {
    const primaryIdx = indices[0];
    const data = getMenuContextData(primaryIdx, indices);
    if (!data) return null;
    const closeFn = () => {
      setMobileSheetIndices(null);
      setMobileExpandedGroup(null);
    };

    return (
      <>
        <div className="ctx-header">{data.headerTitle}</div>

        <div className="ctx-section">
          <span className="ctx-label">Module State</span>
          <div className="ctx-state-row">
            {(['Offline', 'Online', 'Active', 'Overheated'] as ModuleState[]).map((st) => (
              <button
                key={st}
                type="button"
                className={`ctx-pill ${data.allSameState === st ? 'active' : ''}`}
                disabled={
                  (st === 'Active' && !data.anyActiveCapable) ||
                  (st === 'Overheated' && !data.anyOverheatCapable)
                }
                onClick={() => {
                  onSetModulesState(data.validTargets, st);
                  closeFn();
                }}
              >
                {st}
              </button>
            ))}
          </div>
        </div>

        {data.groupedCharges.groups.length > 0 && (
          <div className="ctx-section">
            <span className="ctx-label">
              Charge{data.groupedCharges.top_label ? ` (${data.groupedCharges.top_label} → ${data.groupedCharges.bottom_label})` : ''}
            </span>
            <div className="ctx-variants-list">
              {data.groupedCharges.groups.map((grp, gIdx) => {
                const hasSub = grp.variants.length > 1;
                const expanded = mobileExpandedGroup === gIdx;
                return (
                  <React.Fragment key={grp.label}>
                    <button
                      type="button"
                      className={`ctx-item ${grp.variants.some((v) => data.loadedChargeIds.has(v.type_id)) ? 'current' : ''}`}
                      onClick={() => {
                        if (hasSub) {
                          setMobileExpandedGroup(expanded ? null : gIdx);
                        } else if (grp.variants[0]) {
                          onChangeModulesCharge(data.validTargets, grp.variants[0].type_id);
                          closeFn();
                        }
                      }}
                    >
                      <span className="ctx-variant-name">{grp.label}</span>
                      {hasSub && <span className="ctx-arrow">{expanded ? '▾' : '▸'}</span>}
                    </button>
                    {hasSub && expanded && (
                      <div className="ctx-mobile-sub">
                        {grp.variants.map((v) => (
                          <button
                            key={v.type_id}
                            type="button"
                            className={`ctx-item ${data.loadedChargeIds.has(v.type_id) ? 'current' : ''}`}
                            onClick={() => {
                              onChangeModulesCharge(data.validTargets, v.type_id);
                              closeFn();
                            }}
                          >
                            <span className="ctx-variant-name">{v.name}</span>
                            <span className={`meta-chip ${metaBadgeClass(v.meta_group_name)}`}>
                              {v.meta_group_name}
                            </span>
                          </button>
                        ))}
                      </div>
                    )}
                  </React.Fragment>
                );
              })}
              <button
                type="button"
                className="ctx-item"
                onClick={() => {
                  onChangeModulesCharge(data.validTargets, null);
                  closeFn();
                }}
              >
                <span>Empty</span>
              </button>
            </div>
          </div>
        )}

        {data.variants.length > 1 && (
          <div className="ctx-section">
            <span className="ctx-label">Variations ({data.variants.length})</span>
            <div className="ctx-variants-list">
              {data.variants.map((v) => (
                <button
                  key={v.type_id}
                  type="button"
                  className={`ctx-item ${v.type_id === data.primaryMod.type_id ? 'current' : ''}`}
                  onClick={() => {
                    onSwapModulesVariant(data.validTargets, v.type_id);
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
          </div>
        )}

        <div className="ctx-section">
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              onFillWithModule(primaryIdx);
              closeFn();
            }}
          >
            <span>Fill With Module</span>
          </button>
          <button
            type="button"
            className="ctx-item"
            onClick={() => {
              onDuplicateModule(primaryIdx);
              closeFn();
            }}
          >
            <span>Duplicate Module</span>
          </button>
          {data.validTargets.length === 1 && (
            <button
              type="button"
              className="ctx-item"
              onClick={() => {
                onOpenMutateModal(primaryIdx);
                closeFn();
              }}
            >
              <span>Abyssal Mutaplasmid Sliders...</span>
            </button>
          )}
          <button
            type="button"
            className="ctx-item danger"
            onClick={() => {
              onRemoveModules(data.validTargets);
              closeFn();
            }}
          >
            <span>
              {data.validTargets.length > 1
                ? `Remove ${data.validTargets.length} Modules`
                : 'Remove Module'}
            </span>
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

      {selectedModuleIndices.length > 1 && (
        <div className="selection-banner">
          <span>
            <strong>{selectedModuleIndices.length} modules selected</strong> — right-click to set
            Charge, Variations, or State for all
          </span>
          <button
            type="button"
            className="tb-btn"
            onClick={() => onSelectModules([])}
          >
            Clear (Esc)
          </button>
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
              const overTurrets =
                stats.fitting.turret_hardpoints_used > stats.fitting.turret_hardpoints_total;
              const overLaunchers =
                stats.fitting.launcher_hardpoints_used > stats.fitting.launcher_hardpoints_total;

              return (
                <React.Fragment key={slot}>
                  <tr className="rack-header-row">
                    <td colSpan={6}>
                      <div className="rack-header-inner">
                        <span className={`slot-dot slot-${slot.toLowerCase()}`}>{short}</span>
                        <span className="rack-title">{label}</span>
                        {slot === 'High' && (
                          <span className="rack-hardpoints mono">
                            {(stats.fitting.turret_hardpoints_total > 0 ||
                              stats.fitting.turret_hardpoints_used > 0) && (
                              <span
                                className={`hp-pill ${overTurrets ? 'text-danger' : 'muted'}`}
                                title="Turret Hardpoints Used / Total"
                              >
                                Turrets {stats.fitting.turret_hardpoints_used}/
                                {stats.fitting.turret_hardpoints_total}
                              </span>
                            )}
                            {(stats.fitting.launcher_hardpoints_total > 0 ||
                              stats.fitting.launcher_hardpoints_used > 0) && (
                              <span
                                className={`hp-pill ${overLaunchers ? 'text-danger' : 'muted'}`}
                                title="Launcher Hardpoints Used / Total"
                              >
                                Launchers {stats.fitting.launcher_hardpoints_used}/
                                {stats.fitting.launcher_hardpoints_total}
                              </span>
                            )}
                          </span>
                        )}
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
                    const grouped = info ? getGroupedCharges(mod.type_id) : null;
                    const isSelected = selectedSet.has(idx);
                    const hasMutations =
                      mod.mutaplasmid_overrides &&
                      Object.keys(mod.mutaplasmid_overrides).length > 0;
                    const isSpoolWeapon = info?.group_id === 1986;

                    return (
                      <tr
                        key={`${slot}-${idx}`}
                        className={`mod-row ${isSelected ? 'selected' : ''} ${unavailable ? 'unavailable' : ''}`}
                        onClick={(e) => handleRowClick(idx, e)}
                        onContextMenu={(e) => handleRowContextMenu(idx, e)}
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

                            {grouped && grouped.groups.length > 0 && !unavailable && (
                              <select
                                className="charge-select"
                                value={mod.charge_type_id ?? ''}
                                onClick={(e) => e.stopPropagation()}
                                onChange={(e) => {
                                  const chargeVal = e.target.value ? Number(e.target.value) : null;
                                  const targets =
                                    isSelected && selectedModuleIndices.length > 1
                                      ? selectedModuleIndices
                                      : [idx];
                                  onChangeModulesCharge(targets, chargeVal);
                                }}
                                aria-label={`Charge for ${info?.name ?? mod.type_id}`}
                              >
                                <option value="">— No Charge —</option>
                                {grouped.groups.map((grp) =>
                                  grp.variants.length === 1 ? (
                                    <option
                                      key={grp.variants[0].type_id}
                                      value={grp.variants[0].type_id}
                                    >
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
                            title="Module options (charge / variations / fill / mutate)"
                            onClick={(e) => {
                              e.stopPropagation();
                              const targets =
                                isSelected && selectedModuleIndices.length > 1
                                  ? selectedModuleIndices
                                  : [idx];
                              setMobileExpandedGroup(null);
                              setMobileSheetIndices(targets);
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
                              onRemoveModules([idx]);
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
                        setActiveSubmenu(null);
                        setActiveChargeSub(null);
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
          Shift+Click / Ctrl+Click multi-select · Right-click for Charge / Variations / Fill · Del
          remove · Ctrl+C/V EFT
        </span>
      </div>

      {/* Desktop Pyfa-style cascading right-click context menu */}
      {renderDesktopContextMenu()}

      {/* Touch-friendly / ⋯ Action Sheet Drawer */}
      {mobileSheetIndices !== null && mobileSheetIndices.length > 0 && (
        <div
          className="sheet-backdrop"
          onClick={() => {
            setMobileSheetIndices(null);
            setMobileExpandedGroup(null);
          }}
        >
          <div className="bottom-sheet" onClick={(e) => e.stopPropagation()}>
            {renderMobileSheet(mobileSheetIndices)}
          </div>
        </div>
      )}
    </main>
  );
};
