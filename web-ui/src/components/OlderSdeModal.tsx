import React, { useMemo, useState } from 'react';
import type {
  HistoricalSdeCatalog,
  HistoricalSdeCatalogEntry,
  SdeManifestEntry,
} from '../types';

interface OlderSdeModalProps {
  catalog: HistoricalSdeCatalog | null;
  prebuiltBuilds: SdeManifestEntry[];
  customBuilds: SdeManifestEntry[];
  activeBuild: number | null;
  compareBuild: number | null;
  busyEntryId: string | null;
  progress: { stage: string; pct: number } | null;
  error: string | null;
  onInstallEntry: (entry: HistoricalSdeCatalogEntry) => void;
  onSelectBuild: (build: number) => void;
  onCompareBuild: (build: number) => void;
  onRemoveCustomBuild: (build: number) => void;
  onClose: () => void;
}

function formatCatalogBuildMeta(entry: HistoricalSdeCatalogEntry): string {
  if (entry.format === 'csv') {
    return `Build #${entry.build} • .csv (~${entry.approx_download_mb.toFixed(0)} MB)`;
  }
  return `Fuzzwork Archive • .csv.bz2 (~${entry.approx_download_mb.toFixed(1)} MB)`;
}

export const OlderSdeModal: React.FC<OlderSdeModalProps> = ({
  catalog,
  prebuiltBuilds,
  customBuilds,
  activeBuild,
  compareBuild,
  busyEntryId,
  progress,
  error,
  onInstallEntry,
  onSelectBuild,
  onCompareBuild,
  onRemoveCustomBuild,
  onClose,
}) => {
  const [query, setQuery] = useState('');

  const prebuiltSet = useMemo(() => new Set(prebuiltBuilds.map((b) => b.build)), [prebuiltBuilds]);
  const customSet = useMemo(() => new Set(customBuilds.map((b) => b.build)), [customBuilds]);

  const filteredCatalog = useMemo(() => {
    if (!catalog) return [];
    const q = query.trim().toLowerCase();
    return catalog.entries.filter((e) => {
      if (prebuiltSet.has(e.build)) return false;
      if (!q) return true;
      return (
        e.release_date.toLowerCase().includes(q) ||
        e.label.toLowerCase().includes(q) ||
        String(e.build).includes(q)
      );
    });
  }, [catalog, prebuiltSet, query]);

  const isBusy = busyEntryId !== null;

  return (
    <div className="modal-backdrop" onClick={() => !isBusy && onClose()}>
      <div
        className="modal-box modal-box-wide older-sde-modal"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Load Older SDE"
      >
        <div className="modal-header">
          <h3>Load Older SDE Version</h3>
          <button
            type="button"
            className="icon-btn"
            onClick={onClose}
            disabled={isBusy}
            title={isBusy ? 'Please wait for SDE compilation to finish' : 'Close'}
          >
            ×
          </button>
        </div>

        <div className="sde-caveat-banner" role="note">
          <span className="sde-caveat-icon" aria-hidden="true">
            ⚠
          </span>
          <div>
            <strong>Heads up — manual download &amp; local preprocessing:</strong>
            <p>
              The 5 most recent Tranquility SDEs are pre-compiled for instant switching. Older
              versions are downloaded directly from Fuzzwork and preprocessed locally in your
              browser via WebAssembly, which can take <strong>10–30 seconds</strong> depending on
              your connection and CPU. Once compiled, the stripped bundle (~450 KB) is cached
              locally in IndexedDB for instant future use.
            </p>
          </div>
        </div>

        {progress && (
          <div className="sde-progress-box" role="status">
            <div className="sde-progress-meta">
              <span>{progress.stage}</span>
              <span className="mono">{progress.pct}%</span>
            </div>
            <div className="sde-progress-track">
              <div className="sde-progress-fill" style={{ width: `${progress.pct}%` }} />
            </div>
          </div>
        )}

        {error && <div className="modal-error">{error}</div>}

        {customBuilds.length > 0 && (
          <div className="sde-section">
            <div className="sde-section-title">
              Installed Older SDEs ({customBuilds.length} cached in IndexedDB)
            </div>
            <div className="sde-list">
              {customBuilds.map((b) => {
                const isActive = activeBuild === b.build;
                const isCmp = compareBuild === b.build;
                const kb = Math.max(1, Math.round(b.size_bytes / 1024));
                return (
                  <div key={b.build} className="sde-list-row">
                    <div className="sde-row-info">
                      <span className="sde-row-date mono">{b.release_date || b.label}</span>
                      <span className="sde-row-meta muted">
                        {b.build < 20000000 ? `Build #${b.build} • ` : ''}
                        {kb} KB cached
                      </span>
                    </div>
                    <div className="sde-row-actions">
                      <button
                        type="button"
                        className={`tb-btn ${isActive ? 'tb-btn-good' : ''}`}
                        disabled={isBusy || isActive}
                        onClick={() => {
                          onSelectBuild(b.build);
                          onClose();
                        }}
                      >
                        {isActive ? 'Active' : 'Use'}
                      </button>
                      <button
                        type="button"
                        className={`tb-btn ${isCmp ? 'tb-btn-accent' : ''}`}
                        disabled={isBusy || isActive}
                        onClick={() => {
                          onCompareBuild(b.build);
                          onClose();
                        }}
                      >
                        {isCmp ? 'Comparing' : 'Compare'}
                      </button>
                      <button
                        type="button"
                        className="tb-btn"
                        disabled={isBusy}
                        onClick={() => onRemoveCustomBuild(b.build)}
                        title="Remove from IndexedDB cache"
                      >
                        Remove
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        )}

        <div className="sde-section">
          <div className="sde-section-header">
            <span className="sde-section-title">
              Fuzzwork Historical Archive (2019-11 → present)
            </span>
            <input
              type="search"
              className="sde-search-input"
              placeholder="Filter by year, date, or build…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              disabled={isBusy}
            />
          </div>

          {!catalog || catalog.entries.length === 0 ? (
            <div className="sde-empty muted">
              No historical SDE catalog (`sde-catalog.json`) found in this build.
            </div>
          ) : filteredCatalog.length === 0 ? (
            <div className="sde-empty muted">No historical SDEs match &ldquo;{query}&rdquo;.</div>
          ) : (
            <div className="sde-list sde-list-scroll">
              {filteredCatalog.map((entry) => {
                const installed = customSet.has(entry.build);
                const thisBusy = busyEntryId === entry.id;
                return (
                  <div key={entry.id} className="sde-list-row">
                    <div className="sde-row-info">
                      <span className="sde-row-date mono">{entry.release_date}</span>
                      <span className="sde-row-meta muted">{formatCatalogBuildMeta(entry)}</span>
                    </div>
                    <div className="sde-row-actions">
                      {installed ? (
                        <button
                          type="button"
                          className="tb-btn tb-btn-good"
                          disabled={isBusy}
                          onClick={() => {
                            onSelectBuild(entry.build);
                            onClose();
                          }}
                        >
                          Use (Cached ✓)
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="tb-btn tb-btn-accent"
                          disabled={isBusy}
                          onClick={() => onInstallEntry(entry)}
                        >
                          {thisBusy ? 'Working…' : 'Download & Compile'}
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="modal-actions">
          <button type="button" className="tb-btn" onClick={onClose} disabled={isBusy}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
