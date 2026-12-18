import React, { useState } from 'react';
import type { FittedModule, ShareHashResult, ZipImportResult } from '../types';

export const ImportFitModal: React.FC<{
  onClose: () => void;
  onImportText: (text: string) => string | null;
}> = ({ onClose, onImportText }) => {
  const [text, setText] = useState('');
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const err = onImportText(text);
    if (err) {
      setError(err);
    } else {
      onClose();
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-box" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Import Fit">
        <div className="modal-header">
          <h3>Import EFT or EVE DNA</h3>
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
            placeholder={`[Rifter, My Fit]\n\nDamage Control II\nGyrostabilizer II\n...`}
            autoFocus
          />
          {error && <div className="modal-error">{error}</div>}
          <div className="modal-actions">
            <button type="button" className="tb-btn" onClick={onClose}>
              Cancel
            </button>
            <button type="submit" className="tb-btn tb-btn-accent" disabled={!text.trim()}>
              Import Fit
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

const MUTATABLE_ATTRS: { id: number; label: string }[] = [
  { id: 50, label: 'CPU Usage (tf)' },
  { id: 30, label: 'Powergrid Usage (MW)' },
  { id: 64, label: 'Damage Multiplier' },
  { id: 51, label: 'Rate of Fire / Speed (ms)' },
  { id: 6, label: 'Capacitor Need (GJ)' },
  { id: 68, label: 'Shield Boost Amount (HP)' },
  { id: 84, label: 'Armor Repair Amount (HP)' },
  { id: 72, label: 'Shield Capacity Bonus (HP)' },
  { id: 1159, label: 'Armor HP Bonus (HP)' },
];

export const MutateModuleModal: React.FC<{
  moduleName: string;
  module: FittedModule;
  baseAttrs: Record<string, number>;
  onSave: (overrides: Record<string, number>) => void;
  onClose: () => void;
}> = ({ moduleName, module, baseAttrs, onSave, onClose }) => {
  const [draft, setDraft] = useState<Record<string, string>>(() => {
    const init: Record<string, string> = {};
    for (const [k, v] of Object.entries(module.mutaplasmid_overrides ?? {})) {
      init[k] = String(v);
    }
    return init;
  });

  const handleSave = () => {
    const cleaned: Record<string, number> = {};
    for (const [k, raw] of Object.entries(draft)) {
      const trimmed = raw.trim();
      if (!trimmed) continue;
      const num = Number(trimmed);
      if (Number.isFinite(num)) {
        cleaned[k] = num;
      }
    }
    onSave(cleaned);
    onClose();
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-box" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Abyssal Mutaplasmid Overrides">
        <div className="modal-header">
          <h3>Abyssal Overrides — {moduleName}</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>
        <p className="modal-desc">
          Override base dogma attributes to simulate Abyssal mutaplasmid rolls. Leave blank to use
          the SDE base value.
        </p>
        <div className="mutate-grid">
          {MUTATABLE_ATTRS.map((a) => {
            const key = String(a.id);
            const curBase = baseAttrs[key];
            return (
              <label key={a.id} className="mutate-row">
                <span>
                  {a.label}{' '}
                  {curBase !== undefined && (
                    <span className="muted mono">(cur: {curBase.toFixed(2)})</span>
                  )}
                </span>
                <input
                  className="dense-input mono"
                  type="number"
                  step="any"
                  value={draft[key] ?? ''}
                  placeholder="base"
                  onChange={(e) => setDraft((prev) => ({ ...prev, [key]: e.target.value }))}
                />
              </label>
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
            Reset All
          </button>
          <button type="button" className="tb-btn tb-btn-accent" onClick={handleSave}>
            Apply Overrides
          </button>
        </div>
      </div>
    </div>
  );
};
