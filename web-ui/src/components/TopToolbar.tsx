import React, { useRef } from 'react';
import type { EveSsoSession } from '../esi/eveSsoPkce';
import type { FitState, SdeManifest, ShipStats, SkillProfile } from '../types';

interface TopToolbarProps {
  fit: FitState | null;
  stats: ShipStats | null;
  manifest: SdeManifest | null;
  activeBuild: number | null;
  compareBuild: number | null;
  sdeBusy: boolean;
  cachedSdeBuilds: Set<number>;
  calcTimeMs: number | null;
  esiSession: EveSsoSession | null;
  cloudSession: EveSsoSession | null;
  savedSkillProfiles: SkillProfile[];
  onRenameFit: (name: string) => void;
  onChangeSkillProfile: (profile: SkillProfile) => void;
  onSelectSdeBuild: (build: number) => void;
  onSelectCompareBuild: (build: number | null) => void;
  onOpenOlderSde: () => void;
  onOpenImport: () => void;
  onOpenShare: () => void;
  onOpenCompareFits: () => void;
  onOpenLocalEsi: () => void;
  onOpenCloudSync: () => void;
  onCopyEft: () => void;
  onExportZip: () => void;
  onImportZipFile: (file: File) => void;
}

const LOAD_OLDER_SDE_VALUE = '__load_older_sde__';

const BUILTIN_PROFILES: SkillProfile[] = [
  { name: 'All V', default_level: 5 },
  { name: 'All IV', default_level: 4 },
  { name: 'All III', default_level: 3 },
  { name: 'All 0', default_level: 0 },
];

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
  fit,
  stats,
  manifest,
  activeBuild,
  compareBuild,
  sdeBusy,
  cachedSdeBuilds,
  calcTimeMs,
  esiSession,
  cloudSession,
  savedSkillProfiles,
  onRenameFit,
  onChangeSkillProfile,
  onSelectSdeBuild,
  onSelectCompareBuild,
  onOpenOlderSde,
  onOpenImport,
  onOpenShare,
  onOpenCompareFits,
  onOpenLocalEsi,
  onOpenCloudSync,
  onCopyEft,
  onExportZip,
  onImportZipFile,
}) => {
  const zipInputRef = useRef<HTMLInputElement>(null);
  const allProfiles = [...BUILTIN_PROFILES, ...savedSkillProfiles];

  return (
    <header className="top-toolbar">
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
            value={fit.skills.name}
            onChange={(e) => {
              const found = allProfiles.find((p) => p.name === e.target.value);
              if (found) onChangeSkillProfile(found);
            }}
            title="Character Skill Profile"
            aria-label="Character Skill Profile"
          >
            {allProfiles.map((p) => (
              <option key={p.name} value={p.name}>
                Skills: {p.name}
              </option>
            ))}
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
          <button
            id="btn-compare-fits"
            type="button"
            className="tb-btn"
            onClick={onOpenCompareFits}
            title="Compare any two saved fits side-by-side"
          >
            Compare Fits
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
          <button
            id="btn-local-esi"
            type="button"
            className={`tb-btn ${esiSession ? 'tb-btn-good' : ''}`}
            onClick={onOpenLocalEsi}
            title="Local-Only EVE ESI (PKCE) — character skills, implants, and fittings"
          >
            {esiSession ? `ESI: ${esiSession.characterName}` : 'ESI (PKCE)'}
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
              disabled={sdeBusy}
              onChange={(e) => {
                if (e.target.value === LOAD_OLDER_SDE_VALUE) {
                  onOpenOlderSde();
                  return;
                }
                onSelectSdeBuild(Number(e.target.value));
              }}
              title="Active EVE Static Data Export version (✓ = cached locally in IndexedDB)"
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

        {calcTimeMs !== null && (
          <span className="perf-pill mono" title="WASM Dogma recalculation latency">
            {calcTimeMs < 0.1 ? '<0.1' : calcTimeMs.toFixed(2)}ms
          </span>
        )}
      </div>
    </header>
  );
};
