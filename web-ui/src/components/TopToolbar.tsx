import React, { useEffect, useRef, useState } from 'react';
import type { EveSsoSession } from '../esi/eveSsoPkce';

interface TopToolbarProps {
  calcTimeMs: number | null;
  esiSession: EveSsoSession | null;
  cloudSession: EveSsoSession | null;
  onOpenOlderSde: () => void;
  onOpenImport: () => void;
  onOpenCompareFits: () => void;
  onOpenGraphs: () => void;
  onOpenLocalEsi: () => void;
  onOpenCloudSync: () => void;
  onExportZip: () => void;
  onImportZipFile: (file: File) => void;
  onImportXmlFile: (file: File) => void;
}

export const TopToolbar: React.FC<TopToolbarProps> = ({
  calcTimeMs,
  esiSession,
  cloudSession,
  onOpenOlderSde,
  onOpenImport,
  onOpenCompareFits,
  onOpenGraphs,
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
          title="Compare any two fits (or the same fit across different SDE versions)"
        >
          Compare Fits
        </button>
        <button
          id="btn-fit-graphs"
          type="button"
          className="tb-btn"
          onClick={onOpenGraphs}
          title="Plot Applied DPS, Application %, Volley, Damage over Time, Time-to-Kill, and Capacitor curves"
        >
          Graphs
        </button>

        <div className="toolbar-dropdown" ref={libraryMenuRef}>
          <button
            id="btn-library-menu"
            type="button"
            className={`tb-btn ${showLibraryMenu ? 'tb-btn-open' : ''}`}
            aria-haspopup="menu"
            aria-expanded={showLibraryMenu}
            onClick={() => setShowLibraryMenu((v) => !v)}
            title="Global library backup, import/export, older SDEs, and sync settings"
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
                id="btn-manage-older-sde"
                type="button"
                className="toolbar-dropdown-item"
                role="menuitem"
                onClick={() => {
                  setShowLibraryMenu(false);
                  onOpenOlderSde();
                }}
              >
                <span>Older SDE Versions…</span>
                <span className="muted">Fuzzwork archive</span>
              </button>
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

      {/* Right-aligned global account (ESI) & calc latency */}
      <div className="toolbar-right">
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
