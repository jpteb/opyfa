import React, { useMemo, useState } from 'react';
import {
  beginEvePkceLogin,
  CLOUD_SYNC_SCOPES,
  GAMEPLAY_ESI_SCOPES,
  type EveSsoSession,
} from '../esi/eveSsoPkce';
import type { CloudSyncConfig } from '../storage/StorageProvider';
import type { FitState, ShipStats } from '../types';

/* -------------------------------------------------------------------------- */
/*  General Side-by-Side Fit Comparison Modal (Phase 4)                       */
/* -------------------------------------------------------------------------- */

interface CompareFitsModalProps {
  fits: FitState[];
  initialLeftId: string | null;
  calculateFit: (fit: FitState) => ShipStats | null;
  getShipName: (typeId: number) => string;
  onClose: () => void;
}

interface CompareRow {
  label: string;
  a: number;
  b: number;
  fmt: (v: number) => string;
  invertGood?: boolean;
}

export const CompareFitsModal: React.FC<CompareFitsModalProps> = ({
  fits,
  initialLeftId,
  calculateFit,
  getShipName,
  onClose,
}) => {
  const [leftId, setLeftId] = useState<string>(initialLeftId ?? fits[0]?.id ?? '');
  const [rightId, setRightId] = useState<string>(
    fits.find((f) => f.id !== (initialLeftId ?? fits[0]?.id))?.id ?? fits[0]?.id ?? '',
  );

  const fitA = useMemo(() => fits.find((f) => f.id === leftId) ?? null, [fits, leftId]);
  const fitB = useMemo(() => fits.find((f) => f.id === rightId) ?? null, [fits, rightId]);

  const statsA = useMemo(() => (fitA ? calculateFit(fitA) : null), [fitA, calculateFit]);
  const statsB = useMemo(() => (fitB ? calculateFit(fitB) : null), [fitB, calculateFit]);

  const rows: CompareRow[] = useMemo(() => {
    if (!statsA || !statsB) return [];
    const n1 = (v: number) => v.toFixed(1);
    const n0 = (v: number) => Math.round(v).toLocaleString();
    return [
      { label: 'Total DPS', a: statsA.offense.total_dps, b: statsB.offense.total_dps, fmt: n1 },
      { label: 'Volley / Alpha', a: statsA.offense.total_volley, b: statsB.offense.total_volley, fmt: n0 },
      { label: 'Total EHP', a: statsA.defense.total_ehp, b: statsB.defense.total_ehp, fmt: n0 },
      { label: 'Shield EHP', a: statsA.defense.shield.ehp, b: statsB.defense.shield.ehp, fmt: n0 },
      { label: 'Armor EHP', a: statsA.defense.armor.ehp, b: statsB.defense.armor.ehp, fmt: n0 },
      { label: 'Hull EHP', a: statsA.defense.hull.ehp, b: statsB.defense.hull.ehp, fmt: n0 },
      { label: 'Total Tank (EHP/s)', a: statsA.defense.total_tank_ehps, b: statsB.defense.total_tank_ehps, fmt: n1 },
      { label: 'Cap Capacity (GJ)', a: statsA.capacitor.capacity, b: statsB.capacitor.capacity, fmt: n0 },
      { label: 'Cap Peak Delta (GJ/s)', a: statsA.capacitor.peak_delta_gjs, b: statsB.capacitor.peak_delta_gjs, fmt: n1 },
      { label: 'Max Velocity (m/s)', a: statsA.navigation.max_velocity_ms, b: statsB.navigation.max_velocity_ms, fmt: n0 },
      { label: 'Align Time (s)', a: statsA.navigation.align_time_s, b: statsB.navigation.align_time_s, fmt: (v) => `${v.toFixed(2)}s`, invertGood: true },
      { label: 'Signature Radius (m)', a: statsA.navigation.signature_radius_m, b: statsB.navigation.signature_radius_m, fmt: n0, invertGood: true },
      { label: 'Lock Range (km)', a: statsA.targeting.max_target_range_m / 1000, b: statsB.targeting.max_target_range_m / 1000, fmt: n1 },
      { label: 'Scan Resolution (mm)', a: statsA.targeting.scan_resolution_mm, b: statsB.targeting.scan_resolution_mm, fmt: n0 },
      { label: 'CPU Used (tf)', a: statsA.fitting.cpu_used, b: statsB.fitting.cpu_used, fmt: n1, invertGood: true },
      { label: 'Powergrid Used (MW)', a: statsA.fitting.power_used, b: statsB.fitting.power_used, fmt: n1, invertGood: true },
    ];
  }, [statsA, statsB]);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box modal-wide"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Compare Fits Side-by-Side"
      >
        <div className="modal-header">
          <h3>Side-by-Side Fit Comparison</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="compare-pickers">
          <label className="compare-picker">
            <span className="muted">Baseline (Fit A)</span>
            <select
              id="compare-fit-a"
              className="toolbar-select"
              value={leftId}
              onChange={(e) => setLeftId(e.target.value)}
            >
              {fits.map((f) => (
                <option key={f.id} value={f.id}>
                  [{getShipName(f.ship_type_id)}] {f.name}
                </option>
              ))}
            </select>
          </label>
          <label className="compare-picker">
            <span className="muted">Candidate (Fit B)</span>
            <select
              id="compare-fit-b"
              className="toolbar-select"
              value={rightId}
              onChange={(e) => setRightId(e.target.value)}
            >
              {fits.map((f) => (
                <option key={f.id} value={f.id}>
                  [{getShipName(f.ship_type_id)}] {f.name}
                </option>
              ))}
            </select>
          </label>
        </div>

        {statsA && statsB ? (
          <div className="compare-table-wrap">
            <table className="compare-table mono">
              <thead>
                <tr>
                  <th>Metric</th>
                  <th>Fit A</th>
                  <th>Fit B</th>
                  <th>Delta (B − A)</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => {
                  const diff = r.b - r.a;
                  const pct = Math.abs(r.a) > 1e-6 ? (diff / r.a) * 100 : null;
                  const isGood = r.invertGood ? diff < -0.01 : diff > 0.01;
                  const isBad = r.invertGood ? diff > 0.01 : diff < -0.01;
                  return (
                    <tr key={r.label}>
                      <td className="cmp-label">{r.label}</td>
                      <td>{r.fmt(r.a)}</td>
                      <td>{r.fmt(r.b)}</td>
                      <td className={isGood ? 'delta-pos' : isBad ? 'delta-neg' : 'muted'}>
                        {Math.abs(diff) < 0.01
                          ? '—'
                          : `${diff > 0 ? '+' : ''}${r.fmt(diff)}${pct !== null ? ` (${pct > 0 ? '+' : ''}${pct.toFixed(1)}%)` : ''}`}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="empty-hint">Select two fits to compare.</div>
        )}

        <div className="modal-actions">
          <button type="button" className="tb-btn" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/*  Local-Only Gameplay ESI Modal (Phase 3 — OAuth 2.0 PKCE)                  */
/* -------------------------------------------------------------------------- */

interface LocalEsiModalProps {
  session: EveSsoSession | null;
  savedClientId: string;
  onSaveClientId: (clientId: string) => void;
  onSyncSkills: () => Promise<void>;
  onSyncImplants: () => Promise<void>;
  onImportFittings: () => Promise<void>;
  onDisconnect: () => Promise<void>;
  onClose: () => void;
}

export const LocalEsiModal: React.FC<LocalEsiModalProps> = ({
  session,
  savedClientId,
  onSaveClientId,
  onSyncSkills,
  onSyncImplants,
  onImportFittings,
  onDisconnect,
  onClose,
}) => {
  const [clientId, setClientId] = useState(savedClientId);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const callbackUrl = `${window.location.origin}${window.location.pathname}`;

  const runAction = async (label: string, fn: () => Promise<void>) => {
    setBusy(label);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Local EVE ESI Integration"
      >
        <div className="modal-header">
          <h3>Local EVE ESI (OAuth 2.0 PKCE)</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="privacy-callout">
          <strong>Local-Only Guarantee:</strong> Gameplay ESI tokens are stored exclusively in your
          browser&apos;s <code>IndexedDB</code> and requests go directly to{' '}
          <code>esi.evetech.net</code>. Tokens are never sent to Cloud Sync or included in ZIP
          exports.
        </div>

        {session ? (
          <div className="esi-connected-box">
            <div className="kv-row">
              <span>Connected Pilot</span>
              <span className="mono">
                <strong>{session.characterName}</strong> (#{session.characterId})
              </span>
            </div>
            <div className="kv-row">
              <span>Scopes</span>
              <span className="mono muted">{session.scopes.length} gameplay scopes</span>
            </div>
            <div className="esi-action-grid">
              <button
                type="button"
                className="tb-btn tb-btn-accent"
                disabled={busy !== null}
                onClick={() => runAction('skills', onSyncSkills)}
              >
                {busy === 'skills' ? 'Syncing...' : 'Sync Character Skills'}
              </button>
              <button
                type="button"
                className="tb-btn"
                disabled={busy !== null}
                onClick={() => runAction('implants', onSyncImplants)}
              >
                {busy === 'implants' ? 'Loading...' : 'Load Active Implants'}
              </button>
              <button
                type="button"
                className="tb-btn"
                disabled={busy !== null}
                onClick={() => runAction('fittings', onImportFittings)}
              >
                {busy === 'fittings' ? 'Importing...' : 'Import In-Game Fits'}
              </button>
              <button
                type="button"
                className="tb-btn danger-btn"
                disabled={busy !== null}
                onClick={() => runAction('disconnect', onDisconnect)}
              >
                Disconnect &amp; Wipe Tokens
              </button>
            </div>
          </div>
        ) : (
          <div className="form-stack">
            <label className="field-label">
              <span>EVE Developer App Client ID (no secret required — PKCE)</span>
              <input
                id="esi-client-id-input"
                className="dense-input mono"
                value={clientId}
                onChange={(e) => {
                  setClientId(e.target.value);
                  onSaveClientId(e.target.value);
                }}
                placeholder="Paste Client ID from developers.eveonline.com"
              />
            </label>
            <div className="field-label">
              <span>Callback URL to register in EVE Developers Portal</span>
              <input className="dense-input mono" readOnly value={callbackUrl} onFocus={(e) => e.target.select()} />
            </div>
            <div className="muted" style={{ fontSize: 11 }}>
              Scopes requested: <code>{GAMEPLAY_ESI_SCOPES.join(', ')}</code>
            </div>
            <div className="modal-actions">
              <button type="button" className="tb-btn" onClick={onClose}>
                Cancel
              </button>
              <button
                id="btn-esi-pkce-login"
                type="button"
                className="tb-btn tb-btn-accent"
                disabled={!clientId.trim()}
                onClick={() =>
                  runAction('login', () =>
                    beginEvePkceLogin({
                      purpose: 'gameplay_esi',
                      clientId,
                      redirectUri: callbackUrl,
                    }),
                  )
                }
              >
                Sign In with EVE SSO (PKCE)
              </button>
            </div>
          </div>
        )}

        {error && <div className="modal-error">{error}</div>}
      </div>
    </div>
  );
};

/* -------------------------------------------------------------------------- */
/*  Opt-In Cloud Sync Modal (Phase 4 — EVE SSO publicData Only)               */
/* -------------------------------------------------------------------------- */

interface CloudSyncModalProps {
  config: CloudSyncConfig;
  identitySession: EveSsoSession | null;
  onUpdateConfig: (next: CloudSyncConfig) => void;
  onPull: () => Promise<void>;
  onPush: (force: boolean) => Promise<void>;
  onDisconnect: () => Promise<void>;
  onClose: () => void;
}

export const CloudSyncModal: React.FC<CloudSyncModalProps> = ({
  config,
  identitySession,
  onUpdateConfig,
  onPull,
  onPush,
  onDisconnect,
  onClose,
}) => {
  const [endpoint, setEndpoint] = useState(config.endpoint || 'http://localhost:8787');
  const [clientId, setClientId] = useState(config.clientId || '');
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const callbackUrl = `${window.location.origin}${window.location.pathname}`;

  const runAction = async (label: string, fn: () => Promise<void>) => {
    setBusy(label);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-box"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Opt-In Cloud Sync Settings"
      >
        <div className="modal-header">
          <h3>Opt-In Cloud Sync (Minimal EVE SSO)</h3>
          <button type="button" className="icon-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="privacy-callout">
          <strong>Strict Identity &amp; Isolation:</strong> Cloud Sync is disabled by default.
          Enabling it authenticates with <strong>only <code>{CLOUD_SYNC_SCOPES[0]}</code></strong>{' '}
          and keys records strictly on <code>(character_id, character_owner_hash)</code>. Character
          transfers rotate the owner hash so previous owners automatically lose access. Gameplay ESI
          tokens are never synced.
        </div>

        <div className="form-stack">
          <label className="field-label">
            <span>Sync API Endpoint (opyfa-sync-server)</span>
            <input
              id="cloud-endpoint-input"
              className="dense-input mono"
              value={endpoint}
              onChange={(e) => {
                setEndpoint(e.target.value);
                onUpdateConfig({ ...config, endpoint: e.target.value });
              }}
              placeholder="https://sync.your-domain.example"
            />
          </label>

          {identitySession ? (
            <div className="esi-connected-box">
              <div className="kv-row">
                <span>Sync Identity</span>
                <span className="mono">
                  <strong>{identitySession.characterName}</strong> (#{identitySession.characterId})
                </span>
              </div>
              <div className="kv-row">
                <span>Owner Hash</span>
                <span className="mono muted">
                  {identitySession.characterOwnerHash.slice(0, 12)}…
                </span>
              </div>
              <div className="kv-row">
                <span>Synced Revision</span>
                <span className="mono">
                  rev #{config.lastRevision}
                  {config.lastSyncedAt ? ` · ${config.lastSyncedAt}` : ''}
                </span>
              </div>

              <div className="esi-action-grid">
                <button
                  type="button"
                  className="tb-btn tb-btn-accent"
                  disabled={busy !== null}
                  onClick={() => runAction('pull', onPull)}
                >
                  {busy === 'pull' ? 'Pulling...' : 'Pull from Cloud'}
                </button>
                <button
                  type="button"
                  className="tb-btn tb-btn-accent"
                  disabled={busy !== null}
                  onClick={() => runAction('push', () => onPush(false))}
                >
                  {busy === 'push' ? 'Pushing...' : 'Push to Cloud'}
                </button>
                <button
                  type="button"
                  className="tb-btn"
                  disabled={busy !== null}
                  onClick={() => runAction('force', () => onPush(true))}
                >
                  Force Push (Resolve Conflict)
                </button>
                <button
                  type="button"
                  className="tb-btn danger-btn"
                  disabled={busy !== null}
                  onClick={() => runAction('disable', onDisconnect)}
                >
                  Disable Sync (Local Only)
                </button>
              </div>
            </div>
          ) : (
            <>
              <label className="field-label">
                <span>EVE SSO Client ID (<code>publicData</code> scope only)</span>
                <input
                  id="cloud-client-id-input"
                  className="dense-input mono"
                  value={clientId}
                  onChange={(e) => {
                    setClientId(e.target.value);
                    onUpdateConfig({ ...config, clientId: e.target.value });
                  }}
                  placeholder="EVE SSO Client ID"
                />
              </label>
              <div className="modal-actions">
                <button type="button" className="tb-btn" onClick={onClose}>
                  Stay Local-Only
                </button>
                <button
                  id="btn-cloud-sso-login"
                  type="button"
                  className="tb-btn tb-btn-accent"
                  disabled={!clientId.trim() || !endpoint.trim()}
                  onClick={() => {
                    onUpdateConfig({ ...config, endpoint, clientId, enabled: true });
                    runAction('cloud-login', () =>
                      beginEvePkceLogin({
                        purpose: 'cloud_sync',
                        clientId,
                        redirectUri: callbackUrl,
                        scopes: CLOUD_SYNC_SCOPES,
                      }),
                    );
                  }}
                >
                  Opt In via EVE SSO (publicData)
                </button>
              </div>
            </>
          )}
        </div>

        {error && <div className="modal-error">{error}</div>}
      </div>
    </div>
  );
};
