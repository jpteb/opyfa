import React, { useMemo, useState } from 'react';
import type { FitLibrary, FitState, ItemSummary, MarketGroupNode } from '../types';

export type LeftTab = 'market' | 'fits' | 'ships';

const SLOT_FILTERS = [
  'All',
  'High',
  'Mid',
  'Low',
  'Rig',
  'Subsystem',
  'Drone',
  'Implant',
  'Booster',
  'Charge',
] as const;

// Standard CCP EVE Online top-level Market Group IDs matching Pyfa's Market Browser
const MG_SHIPS = 4;
const MG_SHIP_EQUIPMENT = 9;
const MG_AMMO_CHARGES = 11;
const MG_TRADE_GOODS = 19;
const MG_IMPLANTS_BOOSTERS = 24;
const MG_DRONES = 157;
const MG_DEPLOYABLES = 404; // Deployable Structures (or child of Structures 477)
const MG_STRUCTURES = 477;
const MG_SHIP_MODS = 955; // Parent of Rigs (1111) & Subsystems (1112)
const MG_RIGS = 1111;
const MG_SUBSYSTEMS = 1112;
const MG_FILAMENTS = 2456;

interface LeftPaneProps {
  activeTab: LeftTab;
  onChangeTab: (tab: LeftTab) => void;
  library: FitLibrary;
  activeFitId: string | null;
  ships: ItemSummary[];
  marketTree: MarketGroupNode[];
  marketItems: ItemSummary[];
  listItemsInMarketGroup: (mgId: number) => ItemSummary[];
  searchQuery: string;
  slotFilter: string;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  onSearchQueryChange: (q: string) => void;
  onSlotFilterChange: (slot: string) => void;
  onSelectFit: (fitId: string) => void;
  onCreateFitForShip: (ship: ItemSummary) => void;
  onDuplicateFit: (fit: FitState) => void;
  onDeleteFit: (fitId: string) => void;
  onAddItemToFit: (item: ItemSummary) => void;
  getShipName: (typeId: number) => string;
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

export const LeftPane: React.FC<LeftPaneProps> = ({
  activeTab,
  onChangeTab,
  library,
  activeFitId,
  ships,
  marketTree,
  marketItems,
  listItemsInMarketGroup,
  searchQuery,
  slotFilter,
  searchInputRef,
  onSearchQueryChange,
  onSlotFilterChange,
  onSelectFit,
  onCreateFitForShip,
  onDuplicateFit,
  onDeleteFit,
  onAddItemToFit,
  getShipName,
}) => {
  const [shipFilter, setShipFilter] = useState('');
  const [fitFilter, setFitFilter] = useState('');
  const [expandedMgs, setExpandedMgs] = useState<Set<number>>(
    () => new Set([MG_SHIP_EQUIPMENT]),
  );
  const [selectedMgId, setSelectedMgId] = useState<number | null>(null);
  const [expandedShipMgs, setExpandedShipMgs] = useState<Set<number>>(
    () => new Set([MG_SHIPS]),
  );

  // Build parent -> children map for the EVE Market Group hierarchy
  const { childrenByParent, nodeById, marketRoots, shipRoots } = useMemo(() => {
    const byId = new Map<number, MarketGroupNode>();
    const children = new Map<number | null, MarketGroupNode[]>();

    for (const node of marketTree) {
      byId.set(node.id, node);
    }

    for (const node of marketTree) {
      const p = node.parent_id;
      const list = children.get(p) ?? [];
      list.push(node);
      children.set(p, list);
    }

    for (const list of children.values()) {
      list.sort((a, b) => a.name.localeCompare(b.name));
    }

    // Pyfa-style top-level market roots:
    // Promote Rigs (1111), Subsystems (1112), Filaments (2456), and Deployable Structures (404)
    // alongside Ship Equipment (9), Ammunition & Charges (11), Drones (157), Implants & Boosters (24).
    const promotedMarketRoots: MarketGroupNode[] = [];
    const rootIds = new Set<number>();

    const pushIfPresent = (id: number) => {
      const n = byId.get(id);
      if (n && !rootIds.has(id)) {
        rootIds.add(id);
        promotedMarketRoots.push(n);
      }
    };

    pushIfPresent(MG_AMMO_CHARGES);
    pushIfPresent(MG_DEPLOYABLES);
    pushIfPresent(MG_DRONES);
    pushIfPresent(MG_FILAMENTS);
    pushIfPresent(MG_IMPLANTS_BOOSTERS);
    pushIfPresent(MG_RIGS);
    pushIfPresent(MG_SHIP_EQUIPMENT);
    pushIfPresent(MG_SUBSYSTEMS);

    // Include any other top-level non-Ship market groups that exist (e.g. in sample SDE or future CCP groups)
    const excludedParents = new Set([MG_SHIPS, MG_SHIP_MODS, MG_TRADE_GOODS, MG_STRUCTURES]);
    for (const n of children.get(null) ?? []) {
      if (!excludedParents.has(n.id) && !rootIds.has(n.id)) {
        rootIds.add(n.id);
        promotedMarketRoots.push(n);
      }
    }
    promotedMarketRoots.sort((a, b) => a.name.localeCompare(b.name));

    // Ship tree roots = direct children of EVE's Ships marketGroup (id 4)
    const shipTreeRoots = children.get(MG_SHIPS) ?? [];

    return {
      childrenByParent: children,
      nodeById: byId,
      marketRoots: promotedMarketRoots,
      shipRoots: shipTreeRoots,
    };
  }, [marketTree]);

  // Items in currently selected market group (bottom half of Pyfa Market Browser)
  const selectedGroupItems = useMemo<ItemSummary[]>(() => {
    if (selectedMgId === null) return [];
    return listItemsInMarketGroup(selectedMgId);
  }, [selectedMgId, listItemsInMarketGroup]);

  const isSearchingMarket = searchQuery.trim().length > 0 || slotFilter !== 'All';
  const hasRichMarketTree = marketRoots.length > 0 && marketTree.length > 10;

  const toggleMg = (id: number) => {
    setExpandedMgs((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleShipMg = (id: number) => {
    setExpandedShipMgs((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  // Ships grouped by market_group_id for tree leaf rendering + uncategorized fallback
  const { shipsByMg, ungroupedShips } = useMemo(() => {
    const byMg = new Map<number, ItemSummary[]>();
    const ungrouped: ItemSummary[] = [];
    for (const s of ships) {
      if (s.market_group_id && nodeById.has(s.market_group_id)) {
        const list = byMg.get(s.market_group_id) ?? [];
        list.push(s);
        byMg.set(s.market_group_id, list);
      } else {
        ungrouped.push(s);
      }
    }
    for (const list of byMg.values()) {
      list.sort((a, b) => a.name.localeCompare(b.name));
    }
    ungrouped.sort((a, b) => a.name.localeCompare(b.name));
    return { shipsByMg: byMg, ungroupedShips: ungrouped };
  }, [ships, nodeById]);

  const filteredShipsFlat = useMemo(() => {
    const q = shipFilter.trim().toLowerCase();
    if (!q) return [];
    const tokens = q.split(/\s+/);
    return ships.filter((s) => {
      const hay = `${s.name} ${s.group_name} ${s.meta_group_name}`.toLowerCase();
      return tokens.every((t) => hay.includes(t));
    });
  }, [ships, shipFilter]);

  // Group fits by folder
  const groupedFits = useMemo(() => {
    const q = fitFilter.trim().toLowerCase();
    const map = new Map<string, FitState[]>();
    for (const fit of library.fits) {
      const hull = getShipName(fit.ship_type_id);
      if (
        q &&
        !fit.name.toLowerCase().includes(q) &&
        !hull.toLowerCase().includes(q) &&
        !fit.folder.toLowerCase().includes(q)
      ) {
        continue;
      }
      const key = fit.folder || 'Uncategorized';
      const arr = map.get(key) ?? [];
      arr.push(fit);
      map.set(key, arr);
    }
    return Array.from(map.entries()).sort((a, b) => a[0].localeCompare(b[0]));
  }, [library.fits, fitFilter, getShipName]);

  const renderMarketTreeNodes = (nodes: MarketGroupNode[], depth: number): React.ReactNode =>
    nodes.map((node) => {
      const kids = childrenByParent.get(node.id) ?? [];
      const hasKids = kids.length > 0;
      const isExpanded = expandedMgs.has(node.id);
      const isSelected = selectedMgId === node.id;

      return (
        <React.Fragment key={node.id}>
          <div
            className={`mg-tree-row ${isSelected ? 'selected' : ''}`}
            style={{ paddingLeft: 6 + depth * 13 }}
            onClick={() => {
              if (hasKids) toggleMg(node.id);
              if (node.direct_item_count > 0 || !hasKids) {
                setSelectedMgId(node.id);
              }
            }}
          >
            <span className="mg-chevron">{hasKids ? (isExpanded ? '▾' : '▸') : '·'}</span>
            <span className="mg-name" title={node.name}>
              {node.name}
            </span>
            <span className="mg-count mono muted">{node.total_item_count}</span>
          </div>
          {hasKids && isExpanded && renderMarketTreeNodes(kids, depth + 1)}
        </React.Fragment>
      );
    });

  const renderShipTreeNodes = (nodes: MarketGroupNode[], depth: number): React.ReactNode =>
    nodes.map((node) => {
      const kids = childrenByParent.get(node.id) ?? [];
      const directShips = shipsByMg.get(node.id) ?? [];
      const hasContent = kids.length > 0 || directShips.length > 0;
      if (!hasContent) return null;
      const isExpanded = expandedShipMgs.has(node.id);

      return (
        <React.Fragment key={node.id}>
          <div
            className="mg-tree-row"
            style={{ paddingLeft: 6 + depth * 13 }}
            onClick={() => toggleShipMg(node.id)}
          >
            <span className="mg-chevron">{isExpanded ? '▾' : '▸'}</span>
            <span className="mg-name">{node.name}</span>
            <span className="mg-count mono muted">{node.total_item_count}</span>
          </div>
          {isExpanded && (
            <>
              {renderShipTreeNodes(kids, depth + 1)}
              {directShips.map((ship) => (
                <div
                  key={ship.type_id}
                  className="ship-row"
                  style={{ paddingLeft: 20 + depth * 13 }}
                  onClick={() => onCreateFitForShip(ship)}
                  title={`Create new fit for ${ship.name}`}
                >
                  <span className="ship-row-name">
                    {ship.name}
                    {ship.meta_group_name !== 'T1' && (
                      <span className={`meta-chip ${metaBadgeClass(ship.meta_group_name)}`}>
                        {ship.meta_group_name}
                      </span>
                    )}
                  </span>
                  <span className="ship-new-hint">+ Fit</span>
                </div>
              ))}
            </>
          )}
        </React.Fragment>
      );
    });

  const renderItemRow = (item: ItemSummary) => (
    <div
      key={item.type_id}
      className="market-row"
      draggable
      onDragStart={(e) => {
        e.dataTransfer.setData('application/x-opyfa-item', JSON.stringify(item));
        e.dataTransfer.effectAllowed = 'copy';
      }}
      onDoubleClick={() => onAddItemToFit(item)}
      title={`${item.name} · ${item.group_name} · CPU ${item.cpu} tf · PG ${item.power} MW (Double-click or drag to fit)`}
    >
      <span className={`slot-dot slot-${(item.slot ?? 'other').toLowerCase()}`}>
        {item.slot ? item.slot[0] : '·'}
      </span>
      <div className="market-row-main">
        <span className="market-row-name">
          {item.name}
          {item.meta_group_name !== 'T1' && (
            <span className={`meta-chip ${metaBadgeClass(item.meta_group_name)}`}>
              {item.meta_group_name}
            </span>
          )}
        </span>
        <span className="market-row-sub">
          {item.cpu > 0 || item.power > 0
            ? `${item.cpu}tf / ${item.power}MW`
            : item.calibration > 0
              ? `${item.calibration} cal`
              : item.group_name}
        </span>
      </div>
      <button
        type="button"
        className="mini-add-btn"
        onClick={() => onAddItemToFit(item)}
        aria-label={`Fit ${item.name}`}
      >
        +
      </button>
    </div>
  );

  return (
    <aside className="pane left-pane" aria-label="Browser Pane">
      <div className="pane-tabs" role="tablist">
        <button
          id="tab-market"
          type="button"
          role="tab"
          aria-selected={activeTab === 'market'}
          className={`pane-tab ${activeTab === 'market' ? 'active' : ''}`}
          onClick={() => onChangeTab('market')}
        >
          Market
        </button>
        <button
          id="tab-fits"
          type="button"
          role="tab"
          aria-selected={activeTab === 'fits'}
          className={`pane-tab ${activeTab === 'fits' ? 'active' : ''}`}
          onClick={() => onChangeTab('fits')}
        >
          Fits ({library.fits.length})
        </button>
        <button
          id="tab-ships"
          type="button"
          role="tab"
          aria-selected={activeTab === 'ships'}
          className={`pane-tab ${activeTab === 'ships' ? 'active' : ''}`}
          onClick={() => onChangeTab('ships')}
        >
          Ships ({ships.length})
        </button>
      </div>

      {activeTab === 'market' && (
        <div className="pane-body">
          <div className="search-bar-wrap">
            <input
              id="market-search-input"
              ref={searchInputRef}
              className="dense-input"
              value={searchQuery}
              onChange={(e) => onSearchQueryChange(e.target.value)}
              placeholder="Search all items... (/ or Ctrl+K)"
              aria-label="Search market items"
            />
            {(searchQuery || slotFilter !== 'All') && (
              <button
                type="button"
                className="clear-btn"
                onClick={() => {
                  onSearchQueryChange('');
                  onSlotFilterChange('All');
                }}
                aria-label="Clear search and filter"
                title="Clear search & return to Market Tree"
              >
                ×
              </button>
            )}
          </div>

          <div className="filter-pills">
            {SLOT_FILTERS.map((sf) => (
              <button
                key={sf}
                type="button"
                className={`pill-btn ${slotFilter === sf ? 'active' : ''}`}
                onClick={() => onSlotFilterChange(sf)}
              >
                {sf}
              </button>
            ))}
          </div>

          {!isSearchingMarket && hasRichMarketTree ? (
            <div className="pyfa-market-split">
              <div className="mg-tree-pane" aria-label="Market Groups">
                {renderMarketTreeNodes(marketRoots, 0)}
              </div>
              <div className="mg-items-pane" aria-label="Market Group Items">
                <div className="mg-items-header">
                  <span>
                    {selectedMgId !== null
                      ? nodeById.get(selectedMgId)?.name ?? 'Items'
                      : 'Select a market group'}
                  </span>
                  {selectedMgId !== null && (
                    <span className="mono muted">{selectedGroupItems.length}</span>
                  )}
                </div>
                <div className="dense-list">
                  {selectedMgId === null ? (
                    <div className="empty-hint">
                      Expand a market group above (e.g. Ship Equipment → Turrets &amp; Launchers) or
                      search to browse all items.
                    </div>
                  ) : selectedGroupItems.length === 0 ? (
                    <div className="empty-hint">Expand subcategories above to view items.</div>
                  ) : (
                    selectedGroupItems.map(renderItemRow)
                  )}
                </div>
              </div>
            </div>
          ) : (
            <div className="dense-list">
              {marketItems.length === 0 ? (
                <div className="empty-hint">No matching items in active SDE.</div>
              ) : (
                marketItems.map(renderItemRow)
              )}
            </div>
          )}
        </div>
      )}

      {activeTab === 'fits' && (
        <div className="pane-body">
          <div className="search-bar-wrap">
            <input
              id="fits-search-input"
              className="dense-input"
              value={fitFilter}
              onChange={(e) => setFitFilter(e.target.value)}
              placeholder="Filter saved fits or folders..."
              aria-label="Filter saved fits"
            />
          </div>
          <div className="dense-list">
            {groupedFits.map(([folder, fits]) => (
              <div key={folder} className="tree-group">
                <div className="tree-group-header">
                  <span>▸ {folder}</span>
                  <span className="mono muted">{fits.length}</span>
                </div>
                {fits.map((f) => (
                  <div
                    key={f.id}
                    className={`fit-row ${f.id === activeFitId ? 'selected' : ''}`}
                    onClick={() => onSelectFit(f.id)}
                  >
                    <div className="fit-row-info">
                      <span className="fit-row-name">{f.name}</span>
                      <span className="fit-row-hull">{getShipName(f.ship_type_id)}</span>
                    </div>
                    <div className="fit-row-actions">
                      <button
                        type="button"
                        className="icon-btn"
                        title="Duplicate fit"
                        onClick={(e) => {
                          e.stopPropagation();
                          onDuplicateFit(f);
                        }}
                      >
                        ⧉
                      </button>
                      <button
                        type="button"
                        className="icon-btn danger"
                        title="Delete fit"
                        onClick={(e) => {
                          e.stopPropagation();
                          onDeleteFit(f.id);
                        }}
                      >
                        ×
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            ))}
          </div>
        </div>
      )}

      {activeTab === 'ships' && (
        <div className="pane-body">
          <div className="search-bar-wrap">
            <input
              id="ships-search-input"
              className="dense-input"
              value={shipFilter}
              onChange={(e) => setShipFilter(e.target.value)}
              placeholder={`Search all ${ships.length} ships...`}
              aria-label="Filter ships"
            />
            {shipFilter && (
              <button
                type="button"
                className="clear-btn"
                onClick={() => setShipFilter('')}
                aria-label="Clear ship search"
              >
                ×
              </button>
            )}
          </div>
          <div className="dense-list">
            {shipFilter.trim() ? (
              filteredShipsFlat.length === 0 ? (
                <div className="empty-hint">No matching ships.</div>
              ) : (
                filteredShipsFlat.map((ship) => (
                  <div
                    key={ship.type_id}
                    className="ship-row"
                    onClick={() => onCreateFitForShip(ship)}
                    title={`Create new fit for ${ship.name}`}
                  >
                    <span className="ship-row-name">
                      {ship.name}
                      <span className="muted" style={{ fontSize: 10.5, marginLeft: 6 }}>
                        {ship.group_name}
                      </span>
                    </span>
                    <span className="ship-new-hint">+ Fit</span>
                  </div>
                ))
              )
            ) : shipRoots.length > 0 ? (
              <>
                {renderShipTreeNodes(shipRoots, 0)}
                {ungroupedShips.length > 0 && (
                  <div className="tree-group">
                    <div
                      className="mg-tree-row"
                      style={{ paddingLeft: 6 }}
                      onClick={() => toggleShipMg(-1)}
                    >
                      <span className="mg-chevron">{expandedShipMgs.has(-1) ? '▾' : '▸'}</span>
                      <span className="mg-name">Special Edition / Other</span>
                      <span className="mg-count mono muted">{ungroupedShips.length}</span>
                    </div>
                    {expandedShipMgs.has(-1) &&
                      ungroupedShips.map((ship) => (
                        <div
                          key={ship.type_id}
                          className="ship-row"
                          style={{ paddingLeft: 20 }}
                          onClick={() => onCreateFitForShip(ship)}
                        >
                          <span className="ship-row-name">{ship.name}</span>
                          <span className="ship-new-hint">+ Fit</span>
                        </div>
                      ))}
                  </div>
                )}
              </>
            ) : (
              ships.map((ship) => (
                <div
                  key={ship.type_id}
                  className="ship-row"
                  onClick={() => onCreateFitForShip(ship)}
                >
                  <span>{ship.name}</span>
                  <span className="ship-new-hint">+ Fit</span>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </aside>
  );
};
