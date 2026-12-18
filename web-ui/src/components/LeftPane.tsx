import React, { useMemo, useState } from 'react';
import type { FitLibrary, FitState, ItemSummary } from '../types';

type LeftTab = 'fits' | 'ships' | 'market';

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
] as const;

interface LeftPaneProps {
  library: FitLibrary;
  activeFitId: string | null;
  ships: ItemSummary[];
  marketItems: ItemSummary[];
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

export const LeftPane: React.FC<LeftPaneProps> = ({
  library,
  activeFitId,
  ships,
  marketItems,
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
  const [tab, setTab] = useState<LeftTab>('market');
  const [shipFilter, setShipFilter] = useState('');
  const [fitFilter, setFitFilter] = useState('');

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

  // Group ships by hull class
  const groupedShips = useMemo(() => {
    const q = shipFilter.trim().toLowerCase();
    const map = new Map<string, ItemSummary[]>();
    for (const s of ships) {
      if (
        q &&
        !s.name.toLowerCase().includes(q) &&
        !s.group_name.toLowerCase().includes(q)
      ) {
        continue;
      }
      const arr = map.get(s.group_name) ?? [];
      arr.push(s);
      map.set(s.group_name, arr);
    }
    return Array.from(map.entries());
  }, [ships, shipFilter]);

  return (
    <aside className="pane left-pane" aria-label="Browser Pane">
      <div className="pane-tabs" role="tablist">
        <button
          id="tab-market"
          type="button"
          role="tab"
          aria-selected={tab === 'market'}
          className={`pane-tab ${tab === 'market' ? 'active' : ''}`}
          onClick={() => setTab('market')}
        >
          Market
        </button>
        <button
          id="tab-fits"
          type="button"
          role="tab"
          aria-selected={tab === 'fits'}
          className={`pane-tab ${tab === 'fits' ? 'active' : ''}`}
          onClick={() => setTab('fits')}
        >
          Fits ({library.fits.length})
        </button>
        <button
          id="tab-ships"
          type="button"
          role="tab"
          aria-selected={tab === 'ships'}
          className={`pane-tab ${tab === 'ships' ? 'active' : ''}`}
          onClick={() => setTab('ships')}
        >
          Ships ({ships.length})
        </button>
      </div>

      {tab === 'market' && (
        <div className="pane-body">
          <div className="search-bar-wrap">
            <input
              id="market-search-input"
              ref={searchInputRef}
              className="dense-input"
              value={searchQuery}
              onChange={(e) => onSearchQueryChange(e.target.value)}
              placeholder="Filter modules, drones, implants... (/ or Ctrl+K)"
              aria-label="Filter market items"
            />
            {searchQuery && (
              <button
                type="button"
                className="clear-btn"
                onClick={() => onSearchQueryChange('')}
                aria-label="Clear search"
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

          <div className="dense-list">
            {marketItems.length === 0 ? (
              <div className="empty-hint">No matching items in active SDE.</div>
            ) : (
              marketItems.map((item) => (
                <div
                  key={item.type_id}
                  className="market-row"
                  draggable
                  onDragStart={(e) => {
                    e.dataTransfer.setData('application/x-opyfa-item', JSON.stringify(item));
                    e.dataTransfer.effectAllowed = 'copy';
                  }}
                  onDoubleClick={() => onAddItemToFit(item)}
                  title={`Double-click or drag to fit · CPU ${item.cpu} tf · PG ${item.power} MW`}
                >
                  <span className={`slot-dot slot-${(item.slot ?? 'other').toLowerCase()}`}>
                    {item.slot ? item.slot[0] : '·'}
                  </span>
                  <div className="market-row-main">
                    <span className="market-row-name">{item.name}</span>
                    <span className="market-row-sub">
                      {item.group_name}
                      {item.cpu > 0 || item.power > 0
                        ? ` · ${item.cpu}tf / ${item.power}MW`
                        : item.calibration > 0
                          ? ` · ${item.calibration} cal`
                          : ''}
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
              ))
            )}
          </div>
        </div>
      )}

      {tab === 'fits' && (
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

      {tab === 'ships' && (
        <div className="pane-body">
          <div className="search-bar-wrap">
            <input
              id="ships-search-input"
              className="dense-input"
              value={shipFilter}
              onChange={(e) => setShipFilter(e.target.value)}
              placeholder="Filter hulls by name or class..."
              aria-label="Filter ships"
            />
          </div>
          <div className="dense-list">
            {groupedShips.map(([groupName, groupShips]) => (
              <div key={groupName} className="tree-group">
                <div className="tree-group-header">
                  <span>{groupName}</span>
                  <span className="mono muted">{groupShips.length}</span>
                </div>
                {groupShips.map((ship) => (
                  <div
                    key={ship.type_id}
                    className="ship-row"
                    onClick={() => onCreateFitForShip(ship)}
                    title={`Create new fit for ${ship.name}`}
                  >
                    <span>{ship.name}</span>
                    <span className="ship-new-hint">+ New Fit</span>
                  </div>
                ))}
              </div>
            ))}
          </div>
        </div>
      )}
    </aside>
  );
};
