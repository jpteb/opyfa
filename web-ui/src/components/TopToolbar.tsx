import React, { useEffect, useRef, useState } from 'react';
import type { EveSsoSession } from '../esi/eveSsoPkce';
import type { SdeManifest } from '../types';

interface TopToolbarProps {
  manifest: SdeManifest | null;
  activeBuild: number | null;
  compareBuild: number | null;
  sdeBusy: boolean;
  cachedSdeBuilds: Set<number>;
  calcTimeMs: number | null;
  esiSession: EveSsoSession | null;
  cloudSession: EveSsoSession | null;
  onSelectSdeBuild: (build: number) => void;
  onSelectCompareBuild: (build: number | null) => void;
  onOpenOlderSde: () => void;
  onOpenImport: () => void;
  onOpenCompareFits: () => void;
  onOpenLocalEsi: () => void;
  onOpenCloudSync: () => void;
  onExportZip: () => void;
  onImportZipFile: (file: File) => void;
  onImportXmlFile: (file: File) => void;
}

const LOAD_OLDER_SDE_VALUE = '__load_older_sde__';

function formatSdeShortLabel(label: string, releaseDate: string, build: number): string {
  // Date-keyed legacy Fuzzwork dumps (2019–2025) use YYYYMMDD as build key
  if (build >= 20000000 && releaseDate) {
    return `${releaseDate} (archive)`;
  }
  if (releaseDate && /^Tranquility\b/i.test(label)) {
    return `${releaseDate} (#${build})`;
  }
  return `${label} (#${build})`;
}

export const TopToolbar: React.FC<TopToolbarProps> = ({
  manifest,
  activeBuild,
  compareBuild,
  sdeBusy,
  cachedSdeBuilds,
  calcTimeMs,
  esiSession,
  cloudSession,
  onSelectSdeBuild,
  onSelectCompareBuild,
  onOpenOlderSde,
  onOpenImport,
  onOpenCompareFits,
  onOpenLocalEsi,
  onOpenCloudSync,
  onExportZip,
  onImportZipFile,
  onImportXmlFile,
}) => {
  const zipInputRef = useRef<HTMLInputElement>(null);
  const xmlInputRef = useRef<HTMLInputElement>(null);
  const libraryMenuRef = useRef<HTMLDivElement>(null);
  const [showLibraryMenu, setShowLibraryMenu] = useState(false);

  useEffect(() => {
    if (!showLibraryMenu) return;
    const onPointerDown = (e: MouseEvent) => {
      if (libraryMenuRef.current && !libraryMenuRef.current.contains(e.target as Node)) {
        setShowLibraryMenu(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setShowLibraryMenu(false);
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [showLibraryMenu]);

  return (
    <header className="top-toolbar" aria-label="Global Application Menu">
      {/* Brand & global storage status */}
      <div className="toolbar-brand">
        <span className="brand-mark" aria-hidden="true">
          ◈
        </span>
        <h1 className="brand-title">opyfa</h1>
        <button
          id="btn-cloud-sync"
          type="button"
          className={cloudSession ? 'badge-cloud' : 'badge-local'}
          onClick={onOpenCloudSync}
          title={
            cloudSession
              ? `Cloud Sync active as ${cloudSession.characterName} (publicData only)`
              : 'Local-Only (IndexedDB) — click to configure optional Cloud Sync'
          }
        >
          {cloudSession ? 'SYNC' : 'LOCAL'}
        </button>
      </div>

      {/* Global workspace tools */}
      <div className="toolbar-group">
        <button
          id="btn-import-fit"
          type="button"
          className="tb-btn"
          onClick={onOpenImport}
          title="Import EFT, EVE DNA, or Pyfa XML (or paste directly with Ctrl+V)"
        >
          Import Fit
        </button>
        <button
          id="btn-compare-fits"
          type="button"
          className="tb-btn"
          onClick={onOpenCompareFits}
          title="Compare any two saved fits side-by-side"
        >
          Compare Fits
        </button>

        <div className="toolbar-dropdown" ref={libraryMenuRef}>
          <button
            id="btn-library-menu"
            type="button"
            className={`tb-btn ${showLibraryMenu ? 'tb-btn-open' : ''}`}
            aria-haspopup="menu"
            aria-expanded={showLibraryMenu}
            onClick={() => setShowLibraryMenu((v) => !v)}
            title="Global library backup, import/export, and sync settings"
          >
            Library ▾
          </button>
          {showLibraryMenu && (
            <div className="toolbar-dropdown-menu" role="menu">
              <div className="toolbar-dropdown-heading">Global Library &amp; Data</div>
              <button
                id="btn-export-zip"
                type="button"
                className="toolbar-dropdown-item"
                role="menuitem"
                onClick={() => {
                  setShowLibraryMenu(false);
                  onExportZip();
                }}
              >
                <span>Export Library (.zip)</span>
                <span className="muted">Backup all fits</span>
              </button>
              <button
                id="btn-import-zip"
                type="button"
                className="toolbar-dropdown-item"
                role="menuitem"
                onClick={() => {
                  setShowLibraryMenu(false);
                  zipInputRef.current?.click();
                }}
              >
                <span>Import Library (.zip)</span>
                <span className="muted">Or drag &amp; drop</span>
              </button>
              <button
                id="btn-import-xml"
                type="button"
                className="toolbar-dropdown-item"
                role="menuitem"
                onClick={() => {
                  setShowLibraryMenu(false);
                  xmlInputRef.current?.click();
                }}
              >
                <span>Import Pyfa / EVE XML (.xml)</span>
                <span className="muted">Single or bulk</span>
              </button>
              <div className="toolbar-dropdown-sep" />
              <button
                type="button"
                className="toolbar-dropdown-item"
                role="menuitem"
                onClick={() => {
                  setShowLibraryMenu(false);
                  onOpenCloudSync();
                }}
              >
                <span>Cloud Sync Settings…</span>
                <span className={cloudSession ? 'good' : 'muted'}>
                  {cloudSession ? cloudSession.characterName : 'Local-Only'}
                </span>
              </button>
            </div>
          )}
        </div>

        <input
          ref={zipInputRef}
          type="file"
          accept=".zip"
          style={{ display: 'none' }}
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) onImportZipFile(file);
            e.target.value = '';
          }}
        />
        <input
          ref={xmlInputRef}
          type="file"
          accept=".xml,text/xml,application/xml"
          style={{ display: 'none' }}
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) onImportXmlFile(file);
            e.target.value = '';
          }}
        />
      </div>

      {/* Right-aligned global environment (SDE) & account (ESI) */}
      <div className="toolbar-right">
        {manifest && (
          <div className="toolbar-group sde-controls">
            <label className="sde-label" htmlFor="sde-version-select">
              SDE
            </label>
            <select
              id="sde-version-select"
              className="toolbar-select mono"
              value={activeBuild ?? ''}
              disabled={sdeBusy}
              onChange={(e) => {
                if (e.target.value === LOAD_OLDER_SDE_VALUE) {
                  onOpenOlderSde();
                  return;
                }
                onSelectSdeBuild(Number(e.target.value));
              }}
              title="Global EVE Static Data Export version (✓ = cached locally in IndexedDB)"
            >
              {manifest.builds.map((b) => {
                const isCached = cachedSdeBuilds.has(b.build);
                const short = formatSdeShortLabel(b.label, b.release_date, b.build);
                return (
                  <option key={b.build} value={b.build}>
                    {short}
                    {manifest.builds.length > 1 && isCached ? ' ✓' : ''}
                  </option>
                );
              })}
              <option value={LOAD_OLDER_SDE_VALUE}>+ Load older SDE…</option>
            </select>

            {manifest.builds.length > 1 && (
              <select
                id="sde-compare-select"
                className={`toolbar-select mono ${compareBuild ? 'compare-active' : ''}`}
                value={compareBuild ?? ''}
                disabled={sdeBusy}
                onChange={(e) =>
                  onSelectCompareBuild(e.target.value ? Number(e.target.value) : null)
                }
                title="Compare active fit against another SDE build"
                aria-label="Compare vs SDE"
              >
                <option value="">Compare vs: Off</option>
                {manifest.builds
                  .filter((b) => b.build !== activeBuild)
                  .map((b) => (
                    <option key={b.build} value={b.build}>
                      vs {formatSdeShortLabel(b.label, b.release_date, b.build)}
                    </option>
                  ))}
              </select>
            )}
          </div>
        )}

        <div className="toolbar-divider" aria-hidden="true" />

        <div className="toolbar-group">
          <button
            id="btn-local-esi"
            type="button"
            className={`tb-btn ${esiSession ? 'tb-btn-good' : ''}`}
            onClick={onOpenLocalEsi}
            title="Global EVE Online ESI login (PKCE) — import character skills, implants, and fittings"
          >
            {esiSession ? `ESI: ${esiSession.characterName}` : 'ESI Login'}
          </button>

          {calcTimeMs !== null && (
            <span className="perf-pill mono" title="WASM Dogma recalculation latency">
              {calcTimeMs < 0.1 ? '<0.1' : calcTimeMs.toFixed(2)}ms
            </span>
          )}
        </div>
      </div>
    </header>
  );
};
