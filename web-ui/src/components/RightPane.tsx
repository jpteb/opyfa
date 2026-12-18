import React, { useState } from 'react';
import { formatIsk } from '../esi/marketPrices';
import type { DamageProfile, FitState, ShipStats, StatsDelta } from '../types';

interface RightPaneProps {
  fit: FitState | null;
  stats: ShipStats | null;
  delta: StatsDelta | null;
  damageProfile: DamageProfile;
  onChangeDamageProfile: (profile: DamageProfile) => void;
  getPrice: (typeId: number) => number | undefined;
}

const DAMAGE_PRESETS: { label: string; profile: DamageProfile }[] = [
  { label: 'Uniform', profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 } },
  { label: 'EM', profile: { em: 1, thermal: 0, kinetic: 0, explosive: 0 } },
  { label: 'Therm', profile: { em: 0, thermal: 1, kinetic: 0, explosive: 0 } },
  { label: 'Kin', profile: { em: 0, thermal: 0, kinetic: 1, explosive: 0 } },
  { label: 'Exp', profile: { em: 0, thermal: 0, kinetic: 0, explosive: 1 } },
];

function fmtNum(v: number, digits = 1): string {
  if (!Number.isFinite(v)) return '0';
  if (Math.abs(v) >= 1_000_000) return `${(v / 1_000_000).toFixed(2)}M`;
  if (Math.abs(v) >= 10_000) return `${(v / 1_000).toFixed(1)}k`;
  return v.toFixed(digits);
}

function fmtDuration(sec: number): string {
  if (sec < 60) return `${sec.toFixed(1)}s`;
  const m = Math.floor(sec / 60);
  const s = Math.round(sec % 60);
  return `${m}m ${s}s`;
}

const DeltaTag: React.FC<{ value: number; unit?: string; invertGood?: boolean; digits?: number }> = ({
  value,
  unit = '',
  invertGood = false,
  digits = 1,
}) => {
  if (Math.abs(value) < 0.01) return null;
  const isGood = invertGood ? value < 0 : value > 0;
  const sign = value > 0 ? '+' : '';
  return (
    <span className={`delta-tag mono ${isGood ? 'delta-pos' : 'delta-neg'}`}>
      {sign}
      {value.toFixed(digits)}
      {unit}
    </span>
  );
};

const ResourceBar: React.FC<{
  label: string;
  used: number;
  output: number;
  unit: string;
  outputDelta?: number;
}> = ({ label, used, output, unit, outputDelta }) => {
  const pct = output > 0 ? (used / output) * 100 : used > 0 ? 150 : 0;
  const over = used > output + 0.01;
  return (
    <div className="res-bar-block">
      <div className="res-bar-head">
        <span>{label}</span>
        <span className={`mono ${over ? 'text-danger' : ''}`}>
          {used.toFixed(1)} / {output.toFixed(1)} {unit}
          {outputDelta !== undefined && <DeltaTag value={outputDelta} />}
        </span>
      </div>
      <div className="bar-track">
        <div
          className={`bar-fill ${over ? 'fill-danger' : pct > 85 ? 'fill-warn' : 'fill-ok'}`}
          style={{ width: `${Math.min(100, Math.max(0, pct))}%` }}
        />
      </div>
    </div>
  );
};

export const RightPane: React.FC<RightPaneProps> = ({
  fit,
  stats,
  delta,
  damageProfile,
  onChangeDamageProfile,
  getPrice,
}) => {
  const [offenseView, setOffenseView] = useState<'dps' | 'mining'>('dps');

  if (!stats) {
    return (
      <aside className="pane right-pane" aria-label="Ship Statistics">
        <div className="empty-state">No stats computed yet.</div>
      </aside>
    );
  }

  const { fitting, offense, defense, capacitor, targeting, navigation, drones } = stats;
  const mining = stats.mining ?? {
    miner_yield_m3s: 0,
    drone_yield_m3s: 0,
    total_yield_m3s: 0,
    miner_drain_m3s: 0,
    drone_drain_m3s: 0,
    total_drain_m3s: 0,
  };
  const miningEfficiencyPct =
    mining.total_drain_m3s > 0 ? (mining.total_yield_m3s / mining.total_drain_m3s) * 100 : 100;
  const totalDpsForBar = Math.max(offense.total_dps, 0.001);

  const shipPrice = fit ? (getPrice(fit.ship_type_id) ?? 0) : 0;
  const fittingsPrice = fit
    ? fit.modules.reduce((acc, m) => acc + (getPrice(m.type_id) ?? 0), 0)
    : 0;
  const dronesPrice = fit
    ? fit.drones.reduce((acc, d) => acc + (getPrice(d.type_id) ?? 0) * d.quantity, 0) +
      (fit.fighters ?? []).reduce((acc, f) => acc + (getPrice(f.type_id) ?? 0) * f.quantity, 0)
    : 0;
  const cargoPrice = fit
    ? fit.cargo.reduce((acc, c) => acc + (getPrice(c.type_id) ?? 0) * c.quantity, 0)
    : 0;
  const implantsPrice = fit
    ? fit.implants.reduce((acc, i) => acc + (getPrice(i.type_id) ?? 0), 0)
    : 0;
  const boostersPrice = fit
    ? fit.boosters.reduce((acc, b) => acc + (getPrice(b.type_id) ?? 0), 0)
    : 0;
  const totalPrice =
    shipPrice + fittingsPrice + dronesPrice + cargoPrice + implantsPrice + boostersPrice;

  const activePresetLabel =
    DAMAGE_PRESETS.find(
      (p) =>
        Math.abs(p.profile.em - damageProfile.em) < 0.01 &&
        Math.abs(p.profile.thermal - damageProfile.thermal) < 0.01 &&
        Math.abs(p.profile.kinetic - damageProfile.kinetic) < 0.01 &&
        Math.abs(p.profile.explosive - damageProfile.explosive) < 0.01,
    )?.label ?? 'Custom';

  return (
    <aside className="pane right-pane" aria-label="Ship Statistics">
      {delta && (
        <div className="compare-banner">
          <span>
            Comparing <strong>{delta.current_label}</strong> vs <strong>{delta.baseline_label}</strong>
          </span>
        </div>
      )}

      {/* Fitting Resources */}
      <section className="stat-section">
        <div className="stat-section-head">
          <h2>Resources</h2>
          <span className="mono muted">
            T {fitting.turret_hardpoints_used}/{fitting.turret_hardpoints_total} · L{' '}
            {fitting.launcher_hardpoints_used}/{fitting.launcher_hardpoints_total}
          </span>
        </div>
        <ResourceBar
          label="CPU"
          used={fitting.cpu_used}
          output={fitting.cpu_output}
          unit="tf"
          outputDelta={delta?.cpu_output_delta}
        />
        <ResourceBar
          label="Powergrid"
          used={fitting.power_used}
          output={fitting.power_output}
          unit="MW"
          outputDelta={delta?.power_output_delta}
        />
        <ResourceBar
          label="Calibration"
          used={fitting.calibration_used}
          output={fitting.calibration_output}
          unit=""
        />
      </section>

      {/* Offense / Mining Yield (Pyfa-style toggle) */}
      <section className="stat-section">
        <div className="stat-section-head">
          <div className="stat-section-head-left">
            <h2>{offenseView === 'dps' ? 'Firepower' : 'Mining Yield'}</h2>
            <div className="offense-mode-switch" role="group" aria-label="Toggle Firepower or Mining Yield">
              <button
                type="button"
                className={offenseView === 'dps' ? 'active' : ''}
                onClick={() => setOffenseView('dps')}
                title="Show Firepower (DPS & Volley)"
              >
                DPS
              </button>
              <button
                type="button"
                className={offenseView === 'mining' ? 'active' : ''}
                onClick={() => setOffenseView('mining')}
                title="Show Mining Yield (m³/s & Residue)"
              >
                Mine
              </button>
            </div>
          </div>
          {offenseView === 'dps' ? (
            <span className="mono stat-primary">
              {offense.total_dps.toFixed(1)} DPS
              {delta && <DeltaTag value={delta.dps_delta} />}
            </span>
          ) : (
            <span
              className="mono stat-primary"
              title={`${mining.total_yield_m3s.toFixed(2)} m³/s (${fmtNum(mining.total_yield_m3s * 3600, 0)} m³/h) · ${miningEfficiencyPct.toFixed(1)}% efficiency`}
            >
              {mining.total_yield_m3s.toFixed(1)} m³/s
            </span>
          )}
        </div>

        {offenseView === 'dps' ? (
          <>
            <div className="kv-grid">
              <div className="kv-row">
                <span>Volley</span>
                <span className="mono">
                  {fmtNum(offense.total_volley, 0)}
                  {delta && <DeltaTag value={delta.volley_delta} digits={0} />}
                </span>
              </div>
              <div className="kv-row">
                <span>Turret / Missile</span>
                <span className="mono">
                  {offense.turret_dps.toFixed(1)} / {offense.missile_dps.toFixed(1)}
                </span>
              </div>
              <div className="kv-row">
                <span>Drone DPS</span>
                <span className="mono">{offense.drone_dps.toFixed(1)}</span>
              </div>
              {(offense.smartbomb_dps ?? 0) > 0 && (
                <div className="kv-row">
                  <span>Smartbomb DPS</span>
                  <span className="mono">{(offense.smartbomb_dps ?? 0).toFixed(1)}</span>
                </div>
              )}
            </div>
            {offense.total_dps > 0 && (
              <div className="dmg-bar" title="Damage type split (EM / Therm / Kin / Exp)">
                <div className="dmg-em" style={{ width: `${(offense.em_dps / totalDpsForBar) * 100}%` }} />
                <div
                  className="dmg-th"
                  style={{ width: `${(offense.thermal_dps / totalDpsForBar) * 100}%` }}
                />
                <div
                  className="dmg-ki"
                  style={{ width: `${(offense.kinetic_dps / totalDpsForBar) * 100}%` }}
                />
                <div
                  className="dmg-ex"
                  style={{ width: `${(offense.explosive_dps / totalDpsForBar) * 100}%` }}
                />
              </div>
            )}
          </>
        ) : (
          <div className="kv-grid">
            <div className="kv-row">
              <span>Miner / Drone</span>
              <span className="mono">
                {mining.miner_yield_m3s.toFixed(1)} / {mining.drone_yield_m3s.toFixed(1)} m³/s
              </span>
            </div>
            <div className="kv-row">
              <span>Yield / Hour</span>
              <span className="mono">{fmtNum(mining.total_yield_m3s * 3600, 0)} m³/h</span>
            </div>
            <div
              className="kv-row"
              title={`Total asteroid drain including expected residue: ${fmtNum(mining.total_drain_m3s * 3600, 0)} m³/h`}
            >
              <span>Asteroid Drain</span>
              <span className="mono">{mining.total_drain_m3s.toFixed(1)} m³/s</span>
            </div>
            <div
              className="kv-row"
              title="Effective yield divided by total asteroid drain (100% = zero residue)"
            >
              <span>Efficiency</span>
              <span className="mono">
                {mining.total_drain_m3s > 0 ? `${miningEfficiencyPct.toFixed(1)}%` : '—'}
              </span>
            </div>
          </div>
        )}
      </section>

      {/* Defense */}
      <section className="stat-section">
        <div className="stat-section-head">
          <h2>Defense</h2>
          <span className="mono stat-primary">
            {fmtNum(defense.total_ehp, 0)} EHP
            {delta && <DeltaTag value={delta.ehp_delta} digits={0} />}
          </span>
        </div>

        <div className="profile-row">
          <span className="muted">Profile</span>
          <div className="profile-pills">
            {DAMAGE_PRESETS.map((p) => (
              <button
                key={p.label}
                type="button"
                className={`mini-pill ${activePresetLabel === p.label ? 'active' : ''}`}
                onClick={() => onChangeDamageProfile(p.profile)}
              >
                {p.label}
              </button>
            ))}
          </div>
        </div>

        <table className="resist-table mono">
          <thead>
            <tr>
              <th>Layer</th>
              <th className="r-em">EM</th>
              <th className="r-th">TH</th>
              <th className="r-ki">KI</th>
              <th className="r-ex">EX</th>
              <th>EHP</th>
            </tr>
          </thead>
          <tbody>
            {[
              { name: 'Shield', layer: defense.shield, d: delta?.shield_ehp_delta },
              { name: 'Armor', layer: defense.armor, d: delta?.armor_ehp_delta },
              { name: 'Hull', layer: defense.hull, d: delta?.hull_ehp_delta },
            ].map(({ name, layer, d }) => (
              <tr key={name}>
                <td className="layer-lbl">{name}</td>
                <td>{Math.round(layer.resists.em * 100)}%</td>
                <td>{Math.round(layer.resists.thermal * 100)}%</td>
                <td>{Math.round(layer.resists.kinetic * 100)}%</td>
                <td>{Math.round(layer.resists.explosive * 100)}%</td>
                <td className="ehp-cell">
                  {fmtNum(layer.ehp, 0)}
                  {d !== undefined && <DeltaTag value={d} digits={0} />}
                </td>
              </tr>
            ))}
          </tbody>
        </table>

        <div className="kv-grid" style={{ marginTop: 6 }}>
          <div className="kv-row">
            <span>Passive Shield</span>
            <span className="mono">{defense.passive_shield_regen_ehps.toFixed(1)} EHP/s</span>
          </div>
          {defense.shield_boost_ehps > 0 && (
            <div className="kv-row">
              <span>Shield Boost</span>
              <span className="mono">{defense.shield_boost_ehps.toFixed(1)} EHP/s</span>
            </div>
          )}
          {defense.armor_repair_ehps > 0 && (
            <div className="kv-row">
              <span>Armor Repair</span>
              <span className="mono">{defense.armor_repair_ehps.toFixed(1)} EHP/s</span>
            </div>
          )}
          <div className="kv-row">
            <span>Total Tank</span>
            <span className="mono">{defense.total_tank_ehps.toFixed(1)} EHP/s</span>
          </div>
        </div>
      </section>

      {/* Capacitor */}
      <section className="stat-section">
        <div className="stat-section-head">
          <h2>Capacitor</h2>
          <span className={`mono stat-primary ${capacitor.stable ? 'text-good' : 'text-warn'}`}>
            {capacitor.stable
              ? `Stable ${(capacitor.stable_fraction * 100).toFixed(0)}%`
              : `Lasts ${fmtDuration(capacitor.time_to_empty_s ?? 0)}`}
          </span>
        </div>
        <div className="kv-grid">
          <div className="kv-row">
            <span>Capacity</span>
            <span className="mono">{fmtNum(capacitor.capacity, 0)} GJ</span>
          </div>
          <div className="kv-row">
            <span>Peak Recharge</span>
            <span className="mono">+{capacitor.peak_recharge_gjs.toFixed(1)} GJ/s</span>
          </div>
          <div className="kv-row">
            <span>{capacitor.total_drain_gjs < 0 ? 'Net Cap Inflow' : 'Active Drain'}</span>
            <span className={`mono ${capacitor.total_drain_gjs < 0 ? 'text-good' : ''}`}>
              {capacitor.total_drain_gjs < 0
                ? `+${Math.abs(capacitor.total_drain_gjs).toFixed(1)} GJ/s`
                : `−${capacitor.total_drain_gjs.toFixed(1)} GJ/s`}
            </span>
          </div>
          <div className="kv-row">
            <span>Peak Delta</span>
            <span className={`mono ${capacitor.peak_delta_gjs >= 0 ? 'text-good' : 'text-danger'}`}>
              {capacitor.peak_delta_gjs >= 0 ? '+' : ''}
              {capacitor.peak_delta_gjs.toFixed(1)} GJ/s
            </span>
          </div>
        </div>
      </section>

      {/* Navigation & Targeting */}
      <section className="stat-section">
        <div className="stat-section-head">
          <h2>Navigation</h2>
          <span className="mono stat-primary">
            {navigation.max_velocity_ms.toFixed(0)} m/s
            {delta && <DeltaTag value={delta.max_velocity_delta} digits={0} />}
          </span>
        </div>
        <div className="kv-grid">
          <div className="kv-row">
            <span>Align Time</span>
            <span className="mono">
              {navigation.align_time_s.toFixed(2)}s
              {delta && <DeltaTag value={delta.align_time_delta} invertGood digits={2} />}
            </span>
          </div>
          <div className="kv-row">
            <span>Sig Radius</span>
            <span className="mono">{navigation.signature_radius_m.toFixed(0)} m</span>
          </div>
          <div className="kv-row">
            <span>Mass</span>
            <span className="mono">{fmtNum(navigation.mass_kg, 0)} kg</span>
          </div>
          <div className="kv-row">
            <span>Warp Speed</span>
            <span className="mono">{navigation.warp_speed_aus.toFixed(2)} AU/s</span>
          </div>
        </div>
      </section>

      <section className="stat-section">
        <div className="stat-section-head">
          <h2>Targeting & Drones</h2>
          <span className="mono muted">{targeting.sensor_type}</span>
        </div>
        <div className="kv-grid">
          <div className="kv-row">
            <span>Lock Range</span>
            <span className="mono">{(targeting.max_target_range_m / 1000).toFixed(1)} km</span>
          </div>
          <div className="kv-row">
            <span>Scan Res / Locks</span>
            <span className="mono">
              {targeting.scan_resolution_mm.toFixed(0)} mm · {targeting.max_locked_targets}
            </span>
          </div>
          <div className="kv-row">
            <span>Sensor Strength</span>
            <span className="mono">{targeting.sensor_strength.toFixed(1)} pts</span>
          </div>
          <div className="kv-row">
            <span>Drones Active</span>
            <span className="mono">
              {drones.active_drones}/{drones.max_active_drones} ({drones.bandwidth_used}/
              {drones.bandwidth_total} Mbit)
            </span>
          </div>
          <div className="kv-row">
            <span>Cargo Hold</span>
            <span className="mono">
              {drones.cargo_used_m3.toFixed(0)} / {drones.cargo_total_m3.toFixed(0)} m³
            </span>
          </div>
        </div>
      </section>

      {totalPrice > 0 && (
        <section className="stat-section">
          <div className="stat-section-head">
            <h2>Price (Est. ISK)</h2>
            <span className="mono stat-primary">{formatIsk(totalPrice)} ISK</span>
          </div>
          <div className="kv-grid">
            <div className="kv-row">
              <span>Ship</span>
              <span className="mono">{formatIsk(shipPrice) || '0'} ISK</span>
            </div>
            <div className="kv-row">
              <span>Fittings</span>
              <span className="mono">{formatIsk(fittingsPrice) || '0'} ISK</span>
            </div>
            {dronesPrice > 0 && (
              <div className="kv-row">
                <span>Drones</span>
                <span className="mono">{formatIsk(dronesPrice)} ISK</span>
              </div>
            )}
            {cargoPrice > 0 && (
              <div className="kv-row">
                <span>Cargo</span>
                <span className="mono">{formatIsk(cargoPrice)} ISK</span>
              </div>
            )}
            {(implantsPrice > 0 || (fit && fit.implants.length > 0)) && (
              <div className="kv-row">
                <span>Implants</span>
                <span className="mono">{formatIsk(implantsPrice) || '0'} ISK</span>
              </div>
            )}
            {boostersPrice > 0 && (
              <div className="kv-row">
                <span>Boosters</span>
                <span className="mono">{formatIsk(boostersPrice)} ISK</span>
              </div>
            )}
          </div>
        </section>
      )}
    </aside>
  );
};
