import React, { useState } from 'react';
import type { FittedModule, ShareHashResult, ZipImportResult } from '../types';

export const ImportFitModal: React.FC<{
  onClose: () => void;
  onImportText: (text: string) => string | null;
}> = ({ onClose, onImportText }) => {
  const [text, setText] = useState('');
  const [error, setError] = useState<string | null>(null);
  const fileInputRef = React.useRef<HTMLInputElement>(null);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const err = onImportText(text);
    if (err) {
      setError(err);
    } else {
      onClose();
    }
  };

  const handleLoadFile = async (file: File) => {
    try {
      const content = await file.text();
      setText(content);
      setError(null);
      const err = onImportText(content);
      if (err) {
        setError(err);
      } else {
        onClose();
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Import Fit"
      >
        <div className="modal-header">
          <h3>Import EFT, EVE DNA, or Pyfa XML</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>
        <form onSubmit={handleSubmit}>
          <textarea
            className="modal-textarea mono"
            rows={12}
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder={`Paste EFT, EVE DNA, or Pyfa / EVE XML (<fittings>...</fittings>)\n\n[Rifter, My Fit]\nDamage Control II\nGyrostabilizer II\n...`}
            autoFocus
          />
          {error && <div className="modal-error">{error}</div>}
          <input
            ref={fileInputRef}
            type="file"
            accept=".xml,.txt,text/xml,application/xml,text/plain"
            style={{ display: 'none' }}
            onChange={(e) => {
              const file = e.target.files?.[0];
              if (file) void handleLoadFile(file);
              e.target.value = '';
            }}
          />
          <div className="modal-actions">
            <button
              type="button"
              className="tb-btn"
              onClick={() => fileInputRef.current?.click()}
              style={{ marginRight: 'auto' }}
            >
              Load .xml / .txt File…
            </button>
            <button type="button" className="tb-btn" onClick={onClose}>
              Cancel
            </button>
            <button type="submit" className="tb-btn tb-btn-accent" disabled={!text.trim()}>
              Import
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};

export const ShareFitModal: React.FC<{
  shareResult: ShareHashResult;
  fullUrl: string;
  onCopyUrl: () => void;
  onCopyEft: () => void;
  onCopyDna: () => void;
  onClose: () => void;
}> = ({ shareResult, fullUrl, onCopyUrl, onCopyEft, onCopyDna, onClose }) => {
  const [copied, setCopied] = useState<string | null>(null);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-box" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Share Fit">
        <div className="modal-header">
          <h3>Share Fit (Zero-Server URL Fragment)</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <p className="modal-desc">
          This link embeds the compressed fit directly in the URL fragment (<code>#fit=...</code>).
          No fit data is sent to any server.
        </p>

        {shareResult.is_long_warning && (
          <div className="length-warning-box" role="alert">
            <strong>Long URL Warning ({shareResult.total_length} characters):</strong> This link
            exceeds {shareResult.warn_threshold} characters and may be truncated or rejected by
            apps like Discord or older bookmarks. Use <strong>Copy EFT</strong> instead for
            guaranteed delivery.
          </div>
        )}

        <input className="dense-input mono" readOnly value={fullUrl} onFocus={(e) => e.target.select()} />
        <div className="share-meta mono muted">
          Length: {shareResult.total_length} chars (threshold: {shareResult.warn_threshold})
        </div>

        <div className="modal-actions">
          <button
            type="button"
            className="tb-btn"
            onClick={() => {
              onCopyDna();
              setCopied('EVE DNA copied');
            }}
          >
            Copy DNA
          </button>
          <button
            type="button"
            className={`tb-btn ${shareResult.is_long_warning ? 'tb-btn-accent' : ''}`}
            onClick={() => {
              onCopyEft();
              setCopied('EFT copied');
            }}
          >
            Copy EFT
          </button>
          <button
            type="button"
            className={`tb-btn ${shareResult.is_long_warning ? '' : 'tb-btn-accent'}`}
            onClick={() => {
              onCopyUrl();
              setCopied('Share URL copied');
            }}
          >
            Copy URL
          </button>
        </div>
        {copied && <div className="copied-toast">{copied}</div>}
      </div>
    </div>
  );
};

export const ZipImportModal: React.FC<{
  result: ZipImportResult;
  onConfirm: (mode: 'merge_skip' | 'merge_rename' | 'replace') => void;
  onClose: () => void;
}> = ({ result, onConfirm, onClose }) => {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-box" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Import Library ZIP">
        <div className="modal-header">
          <h3>Import Library (.zip)</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>
        <p className="modal-desc">
          Parsed <strong>{result.library.fits.length}</strong> fits across{' '}
          <strong>{result.library.folders.length}</strong> folders{' '}
          {result.used_manifest
            ? '(full metadata restored via library.json).'
            : '(reconstructed from EFT .txt files and ZIP folders).'}
        </p>

        {result.warnings.length > 0 && (
          <div className="modal-warnings mono">
            {result.warnings.slice(0, 6).map((w, i) => (
              <div key={i}>• {w}</div>
            ))}
          </div>
        )}

        <div className="modal-actions">
          <button type="button" className="tb-btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="tb-btn" onClick={() => onConfirm('merge_skip')}>
            Merge (Skip Dupes)
          </button>
          <button type="button" className="tb-btn tb-btn-accent" onClick={() => onConfirm('merge_rename')}>
            Merge (Rename Dupes)
          </button>
          <button type="button" className="tb-btn danger-btn" onClick={() => onConfirm('replace')}>
            Replace Library
          </button>
        </div>
      </div>
    </div>
  );
};

const MUTATABLE_ATTRS: { id: number; label: string; highIsGood: boolean }[] = [
  { id: 50, label: 'CPU Usage (tf)', highIsGood: false },
  { id: 30, label: 'Powergrid Usage (MW)', highIsGood: false },
  { id: 64, label: 'Damage Multiplier', highIsGood: true },
  { id: 51, label: 'Rate of Fire / Speed (ms)', highIsGood: false },
  { id: 6, label: 'Capacitor Need (GJ)', highIsGood: false },
  { id: 68, label: 'Shield Boost Amount (HP)', highIsGood: true },
  { id: 84, label: 'Armor Repair Amount (HP)', highIsGood: true },
  { id: 72, label: 'Shield Capacity Bonus (HP)', highIsGood: true },
  { id: 1159, label: 'Armor HP Bonus (HP)', highIsGood: true },
];

type MutaplasmidTier = 'decayed' | 'gravid' | 'unstable';

const TIER_RANGE: Record<MutaplasmidTier, number> = {
  decayed: 0.12,
  gravid: 0.22,
  unstable: 0.35,
};

export const MutateModuleModal: React.FC<{
  moduleName: string;
  module: FittedModule;
  baseAttrs: Record<string, number>;
  onSave: (overrides: Record<string, number>) => void;
  onClose: () => void;
}> = ({ moduleName, module, baseAttrs, onSave, onClose }) => {
  const [tier, setTier] = useState<MutaplasmidTier>('gravid');
  const [draft, setDraft] = useState<Record<string, number>>(() => ({
    ...(module.mutaplasmid_overrides ?? {}),
  }));

  const relevantAttrs = MUTATABLE_ATTRS.filter(
    (a) => baseAttrs[String(a.id)] !== undefined || draft[String(a.id)] !== undefined,
  );
  const shownAttrs = relevantAttrs.length > 0 ? relevantAttrs : MUTATABLE_ATTRS.slice(0, 5);
  const spread = TIER_RANGE[tier];

  const handleRandomRoll = () => {
    const rolled: Record<string, number> = {};
    for (const a of shownAttrs) {
      const key = String(a.id);
      const base = baseAttrs[key];
      if (base === undefined || Math.abs(base) < 1e-6) continue;
      const factor = 1 + (Math.random() * 2 - 1) * spread;
      rolled[key] = Number((base * factor).toFixed(2));
    }
    setDraft(rolled);
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box modal-wide"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Abyssal Mutaplasmid Sliders"
      >
        <div className="modal-header">
          <h3>Abyssal Mutaplasmid — {moduleName}</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="abyssal-tier-bar">
          <span className="muted">Mutaplasmid Class:</span>
          {(['decayed', 'gravid', 'unstable'] as MutaplasmidTier[]).map((t) => (
            <button
              key={t}
              type="button"
              className={`pill-btn ${tier === t ? 'active' : ''}`}
              onClick={() => setTier(t)}
            >
              {t[0].toUpperCase() + t.slice(1)} (±{Math.round(TIER_RANGE[t] * 100)}%)
            </button>
          ))}
          <button
            type="button"
            className="tb-btn"
            style={{ marginLeft: 'auto' }}
            onClick={handleRandomRoll}
          >
            Random Roll
          </button>
        </div>

        <div className="mutate-grid">
          {shownAttrs.map((a) => {
            const key = String(a.id);
            const base = baseAttrs[key];
            const current = draft[key] ?? base;
            const hasBase = base !== undefined && Math.abs(base) > 1e-6;
            const minVal = hasBase ? base * (1 - spread) : 0;
            const maxVal = hasBase ? base * (1 + spread) : 100;
            const pctDiff =
              hasBase && current !== undefined ? ((current - base) / base) * 100 : 0;
            const isGood = a.highIsGood ? pctDiff > 0.2 : pctDiff < -0.2;
            const isBad = a.highIsGood ? pctDiff < -0.2 : pctDiff > 0.2;

            return (
              <div key={a.id} className="abyssal-slider-row">
                <div className="abyssal-slider-head">
                  <span>{a.label}</span>
                  <span className="mono">
                    {hasBase && <span className="muted">base {base.toFixed(2)} → </span>}
                    <strong>{current !== undefined ? current.toFixed(2) : '—'}</strong>
                    {Math.abs(pctDiff) >= 0.2 && (
                      <span className={`delta-tag ${isGood ? 'delta-pos' : isBad ? 'delta-neg' : ''}`}>
                        {pctDiff > 0 ? '+' : ''}
                        {pctDiff.toFixed(1)}%
                      </span>
                    )}
                  </span>
                </div>
                <div className="abyssal-slider-controls">
                  {hasBase && (
                    <input
                      type="range"
                      min={minVal}
                      max={maxVal}
                      step={Math.max(0.01, (maxVal - minVal) / 100)}
                      value={current ?? base}
                      className={`abyssal-range ${isGood ? 'range-good' : isBad ? 'range-bad' : ''}`}
                      onChange={(e) =>
                        setDraft((prev) => ({
                          ...prev,
                          [key]: Number(Number(e.target.value).toFixed(2)),
                        }))
                      }
                    />
                  )}
                  <input
                    className="dense-input mono"
                    style={{ width: 96 }}
                    type="number"
                    step="any"
                    value={draft[key] ?? ''}
                    placeholder={hasBase ? base.toFixed(2) : 'base'}
                    onChange={(e) => {
                      const raw = e.target.value.trim();
                      if (!raw) {
                        setDraft((prev) => {
                          const next = { ...prev };
                          delete next[key];
                          return next;
                        });
                      } else {
                        const num = Number(raw);
                        if (Number.isFinite(num)) {
                          setDraft((prev) => ({ ...prev, [key]: num }));
                        }
                      }
                    }}
                  />
                </div>
              </div>
            );
          })}
        </div>

        <div className="modal-actions">
          <button
            type="button"
            className="tb-btn"
            onClick={() => {
              onSave({});
              onClose();
            }}
          >
            Reset to Base
          </button>
          <button
            type="button"
            className="tb-btn tb-btn-accent"
            onClick={() => {
              onSave(draft);
              onClose();
            }}
          >
            Apply Mutation
          </button>
        </div>
      </div>
    </div>
  );
};
