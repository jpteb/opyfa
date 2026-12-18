import React, { useRef } from 'react';
import type { FitState, SdeManifest, ShipStats } from '../types';

interface TopToolbarProps {
  fit: FitState | null;
  stats: ShipStats | null;
  manifest: SdeManifest | null;
  activeBuild: number | null;
  compareBuild: number | null;
  calcTimeMs: number | null;
  onRenameFit: (name: string) => void;
  onChangeSkillLevel: (level: number) => void;
  onSelectSdeBuild: (build: number) => void;
  onSelectCompareBuild: (build: number | null) => void;
  onOpenImport: () => void;
  onOpenShare: () => void;
  onCopyEft: () => void;
  onExportZip: () => void;
  onImportZipFile: (file: File) => void;
}

export const TopToolbar: React.FC<TopToolbarProps> = ({
  fit,
  stats,
  manifest,
  activeBuild,
  compareBuild,
  calcTimeMs,
  onRenameFit,
  onChangeSkillLevel,
  onSelectSdeBuild,
  onSelectCompareBuild,
  onOpenImport,
  onOpenShare,
  onCopyEft,
  onExportZip,
  onImportZipFile,
}) => {
  const zipInputRef = useRef<HTMLInputElement>(null);

  return (
    <header className="top-toolbar">
      <div className="toolbar-brand">
        <span className="brand-mark" aria-hidden="true">
          ◈
        </span>
        <h1 className="brand-title">opyfa</h1>
        <span className="badge-local" title="Fits & SDE bundles stored locally in IndexedDB">
          LOCAL
        </span>
      </div>

      {fit && (
        <div className="toolbar-fit-meta">
          <span className="hull-tag">{stats?.ship_name ?? `#${fit.ship_type_id}`}</span>
          <input
            id="fit-name-input"
            className="fit-name-input"
            value={fit.name}
            onChange={(e) => onRenameFit(e.target.value)}
            aria-label="Fit Name"
            placeholder="Fit Name"
          />
          <select
            id="skill-profile-select"
            className="toolbar-select"
            value={fit.skills.default_level}
            onChange={(e) => onChangeSkillLevel(Number(e.target.value))}
            title="Character Skill Profile"
            aria-label="Character Skill Profile"
          >
            <option value={5}>Skills: All V</option>
            <option value={4}>Skills: All IV</option>
            <option value={3}>Skills: All III</option>
            <option value={0}>Skills: All 0</option>
          </select>
        </div>
      )}

      <div className="toolbar-actions">
        <div className="toolbar-group">
          <button
            id="btn-import-fit"
            type="button"
            className="tb-btn"
            onClick={onOpenImport}
            title="Import EFT or EVE DNA (or paste directly with Ctrl+V)"
          >
            Import
          </button>
          <button
            id="btn-copy-eft"
            type="button"
            className="tb-btn"
            onClick={onCopyEft}
            disabled={!fit}
            title="Copy active fit in EFT format (Ctrl+C)"
          >
            Copy EFT
          </button>
          <button
            id="btn-share-fit"
            type="button"
            className="tb-btn tb-btn-accent"
            onClick={onOpenShare}
            disabled={!fit}
            title="Share serverless compressed URL (#fit=...)"
          >
            Share
          </button>
        </div>

        <div className="toolbar-group">
          <button
            id="btn-export-zip"
            type="button"
            className="tb-btn"
            onClick={onExportZip}
            title="Export entire fit library + folders to portable .zip"
          >
            Export .zip
          </button>
          <button
            id="btn-import-zip"
            type="button"
            className="tb-btn"
            onClick={() => zipInputRef.current?.click()}
            title="Import portable .zip backup (or drag & drop a .zip anywhere)"
          >
            Import .zip
          </button>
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
        </div>

        {manifest && (
          <div className="toolbar-group sde-controls">
            <label className="sde-label" htmlFor="sde-version-select">
              SDE
            </label>
            <select
              id="sde-version-select"
              className="toolbar-select mono"
              value={activeBuild ?? ''}
              onChange={(e) => onSelectSdeBuild(Number(e.target.value))}
              title="Active EVE Static Data Export version"
            >
              {manifest.builds.map((b) => (
                <option key={b.build} value={b.build}>
                  {b.label} (#{b.build})
                </option>
              ))}
            </select>

            <select
              id="sde-compare-select"
              className={`toolbar-select mono ${compareBuild ? 'compare-active' : ''}`}
              value={compareBuild ?? ''}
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
                    vs {b.label}
                  </option>
                ))}
            </select>
          </div>
        )}

        {calcTimeMs !== null && (
          <span className="perf-pill mono" title="WASM Dogma recalculation latency">
            {calcTimeMs < 0.1 ? '<0.1' : calcTimeMs.toFixed(2)}ms
          </span>
        )}
      </div>
    </header>
  );
};
