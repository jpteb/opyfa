//! EVE Online thermodynamics rack heat propagation and burnout time simulator.
//!
//! Models each rack (`High`, `Mid`, `Low`) independently using EVE's continuous rack heat curve:
//! - Heat generation while modules are actively overheating:
//!   `H(t + dt) = 1 - (1 - H(t)) * exp(-k * dt)`
//!   where `k = heatGenerationMultiplier * sum(heatAbsorbtionRateModifier)`
//! - Heat dissipation when no module in the rack is actively generating heat:
//!   `H(t + dt) = H(t) * exp(-dissipationRate * dt)`
//! - Expected heat damage per cycle completion of overheated module `i` onto online module `j`:
//!   `E[dmg(j)] = H(t) * (onlineHiMidLow / totalHiMidLowRig) * heatAttenuation^|j - i| * heatDamage_i`

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A single online module positioned sequentially in a rack (`High`, `Mid`, or `Low`).
#[derive(Debug, Clone)]
pub struct RackHeatModule {
    /// Original index into `FitState.modules`.
    pub module_index: usize,
    /// True if this module is currently set to `ModuleState::Overheated`.
    pub is_overheated: bool,
    /// Module structure HP before burnout (`hp`, typically `40.0`).
    pub hp: f64,
    /// Heat damage dealt per cycle (already scaled by Thermodynamics skill & hull bonuses).
    pub heat_damage: f64,
    /// Rack heat absorption rate per second while overheated (`heatAbsorbtionRateModifier`).
    pub heat_absorbtion: f64,
    /// Cycle duration in seconds (`> 0`).
    pub cycle_time_s: f64,
    /// Optional reload time in seconds after `charge_count` cycles.
    pub reload_time_s: f64,
    /// Number of cycles per magazine (`0` = no reloads).
    pub charge_count: u32,
}

/// Rack-level thermodynamics parameters from the ship hull.
#[derive(Debug, Clone, Copy)]
pub struct RackHeatConfig {
    /// Hull `heatGenerationMultiplier` (e.g., `1.0` frigate, `0.75` T3C/cruiser).
    pub heat_gen_mult: f64,
    /// Rack `heatAttenuation` (`0.25..0.84` depending on slot count).
    pub heat_attenuation: f64,
    /// Rack `heatDissipationRate` (typically `0.01`/s).
    pub dissipation_rate: f64,
    /// Ratio `online_hi_mid_low / total_hi_mid_low_rig` in `(0.0, 1.0]`.
    pub slot_ratio: f64,
}

#[derive(Debug, Clone, Copy)]
enum EventKind {
    CycleComplete,
    ReloadComplete,
}

#[derive(Debug, Clone, Copy)]
struct HeatEvent {
    time_ms: u64,
    rack_pos: usize,
    kind: EventKind,
}

impl PartialEq for HeatEvent {
    fn eq(&self, other: &Self) -> bool {
        self.time_ms == other.time_ms && self.rack_pos == other.rack_pos
    }
}
impl Eq for HeatEvent {}

impl PartialOrd for HeatEvent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeatEvent {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by earliest time, then rack position for determinism
        other
            .time_ms
            .cmp(&self.time_ms)
            .then_with(|| other.rack_pos.cmp(&self.rack_pos))
    }
}

/// Fallback EVE rack heat attenuation by slot count when absent from a minimal test SDE.
pub fn default_heat_attenuation(total_rack_slots: u32) -> f64 {
    match total_rack_slots {
        0 | 1 => 0.25,
        2 => 0.50,
        3 => 0.63,
        4 => 0.71,
        5 => 0.76,
        6 => 0.79,
        7 => 0.82,
        _ => 0.84,
    }
}

/// Simulate rack overheating and return `(module_index, burnout_time_s)` for every module in
/// `rack` that burns out within the 1-hour simulation horizon.
pub fn simulate_rack_heat(
    rack: &[RackHeatModule],
    cfg: RackHeatConfig,
) -> Vec<(usize, f64)> {
    let n = rack.len();
    if n == 0 {
        return Vec::new();
    }

    let has_any_overheated = rack
        .iter()
        .any(|m| m.is_overheated && m.cycle_time_s > 0.0 && m.heat_damage > 0.0);
    if !has_any_overheated {
        return Vec::new();
    }

    let mut damage = vec![0.0_f64; n];
    let mut burned_out = vec![false; n];
    let mut reloading = vec![false; n];
    let mut shots = vec![0_u32; n];
    let mut burnout_time: Vec<Option<f64>> = vec![None; n];

    let mut heap = BinaryHeap::new();
    for (pos, m) in rack.iter().enumerate() {
        if m.is_overheated && m.cycle_time_s > 0.0 {
            let cyc_ms = (m.cycle_time_s * 1000.0).round().max(1.0) as u64;
            heap.push(HeatEvent {
                time_ms: cyc_ms,
                rack_pos: pos,
                kind: EventKind::CycleComplete,
            });
        }
    }

    const MAX_SIM_MS: u64 = 3_600_000; // 1 hour cap
    let mut rack_heat = 0.0_f64;
    let mut last_time_ms = 0_u64;

    while let Some(first_ev) = heap.pop() {
        let now_ms = first_ev.time_ms;
        if now_ms > MAX_SIM_MS {
            break;
        }

        // Collect all events firing at the exact same millisecond for perfect rack symmetry
        let mut batch = vec![first_ev];
        while let Some(peek) = heap.peek() {
            if peek.time_ms == now_ms {
                batch.push(heap.pop().unwrap());
            } else {
                break;
            }
        }

        // Advance continuous rack heat over elapsed interval
        if now_ms > last_time_ms {
            let dt_s = (now_ms - last_time_ms) as f64 / 1000.0;
            let k: f64 = rack
                .iter()
                .enumerate()
                .filter(|&(i, m)| m.is_overheated && !burned_out[i] && !reloading[i])
                .map(|(_, m)| m.heat_absorbtion.max(0.0))
                .sum::<f64>()
                * cfg.heat_gen_mult.max(0.0);

            if k > 1e-12 {
                rack_heat = 1.0 - (1.0 - rack_heat) * (-k * dt_s).exp();
            } else if cfg.dissipation_rate > 0.0 {
                rack_heat *= (-cfg.dissipation_rate * dt_s).exp();
            }
            rack_heat = rack_heat.clamp(0.0, 0.999999);
            last_time_ms = now_ms;
        }

        let base_prob = rack_heat * cfg.slot_ratio;
        let time_s = now_ms as f64 / 1000.0;
        let mut dmg_delta = vec![0.0_f64; n];
        let mut max_src_cycle = vec![0.0_f64; n];
        let mut cycled_positions = Vec::new();

        for ev in batch {
            let pos = ev.rack_pos;
            if burned_out[pos] {
                continue;
            }
            let m = &rack[pos];
            match ev.kind {
                EventKind::ReloadComplete => {
                    reloading[pos] = false;
                    let cyc_ms = (m.cycle_time_s * 1000.0).round().max(1.0) as u64;
                    heap.push(HeatEvent {
                        time_ms: now_ms.saturating_add(cyc_ms),
                        rack_pos: pos,
                        kind: EventKind::CycleComplete,
                    });
                }
                EventKind::CycleComplete => {
                    cycled_positions.push(pos);
                    for j in 0..n {
                        if burned_out[j] {
                            continue;
                        }
                        let dist = (j as isize - pos as isize).unsigned_abs() as i32;
                        let prob = (base_prob * cfg.heat_attenuation.powi(dist)).clamp(0.0, 1.0);
                        let expected_dmg = prob * m.heat_damage;
                        if expected_dmg > 0.0 {
                            dmg_delta[j] += expected_dmg;
                            if m.cycle_time_s > max_src_cycle[j] {
                                max_src_cycle[j] = m.cycle_time_s;
                            }
                        }
                    }
                }
            }
        }

        // Apply simultaneous damage and record burnouts
        for j in 0..n {
            if burned_out[j] || dmg_delta[j] <= 0.0 {
                continue;
            }
            let prev_dmg = damage[j];
            damage[j] += dmg_delta[j];
            let max_hp = if rack[j].hp > 0.0 { rack[j].hp } else { 40.0 };
            if damage[j] >= max_hp {
                let frac = ((max_hp - prev_dmg) / dmg_delta[j]).clamp(0.0, 1.0);
                let exact_t = (time_s - max_src_cycle[j] * (1.0 - frac)).max(0.0);
                burned_out[j] = true;
                burnout_time[j] = Some(exact_t);
            }
        }

        // Schedule next cycle (or reload pause) for modules that did not burn out
        for pos in cycled_positions {
            if burned_out[pos] {
                continue;
            }
            let m = &rack[pos];
            let cyc_ms = (m.cycle_time_s * 1000.0).round().max(1.0) as u64;
            shots[pos] = shots[pos].saturating_add(1);
            if m.charge_count > 0 && m.reload_time_s > 0.0 && shots[pos] % m.charge_count == 0 {
                reloading[pos] = true;
                let reload_ms = (m.reload_time_s * 1000.0).round().max(1.0) as u64;
                heap.push(HeatEvent {
                    time_ms: now_ms.saturating_add(reload_ms),
                    rack_pos: pos,
                    kind: EventKind::ReloadComplete,
                });
            } else {
                heap.push(HeatEvent {
                    time_ms: now_ms.saturating_add(cyc_ms),
                    rack_pos: pos,
                    kind: EventKind::CycleComplete,
                });
            }
        }
    }

    rack.iter()
        .enumerate()
        .filter_map(|(i, m)| burnout_time[i].map(|t| (m.module_index, t)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_overheated_mwd_burns_out_in_realistic_eve_time() {
        // 50MN MWD on cruiser: heatDamage=8.55 (Thermo V), absorption=0.04, cycle=10s, genMult=0.75
        let rack = vec![RackHeatModule {
            module_index: 0,
            is_overheated: true,
            hp: 40.0,
            heat_damage: 8.55,
            heat_absorbtion: 0.04,
            cycle_time_s: 10.0,
            reload_time_s: 0.0,
            charge_count: 0,
        }];
        let res = simulate_rack_heat(
            &rack,
            RackHeatConfig {
                heat_gen_mult: 0.75,
                heat_attenuation: 0.78,
                dissipation_rate: 0.01,
                slot_ratio: 15.0 / 18.0,
            },
        );
        assert_eq!(res.len(), 1);
        let t = res[0].1;
        // Typically ~80-115s for a single overheated 50MN MWD on a cruiser with Thermo V
        assert!(t > 60.0 && t < 150.0, "unexpected MWD burnout time: {t}s");
    }

    #[test]
    fn adjacent_overheated_modules_burn_out_faster_than_isolated() {
        let single = vec![RackHeatModule {
            module_index: 0,
            is_overheated: true,
            hp: 40.0,
            heat_damage: 1.35,
            heat_absorbtion: 0.02,
            cycle_time_s: 6.0,
            reload_time_s: 0.0,
            charge_count: 0,
        }];
        let full_rack: Vec<RackHeatModule> = (0..6)
            .map(|i| RackHeatModule {
                module_index: i,
                is_overheated: true,
                hp: 40.0,
                heat_damage: 1.35,
                heat_absorbtion: 0.02,
                cycle_time_s: 6.0,
                reload_time_s: 0.0,
                charge_count: 0,
            })
            .collect();
        let cfg = RackHeatConfig {
            heat_gen_mult: 0.75,
            heat_attenuation: 0.79,
            dissipation_rate: 0.01,
            slot_ratio: 0.85,
        };
        let t_single = simulate_rack_heat(&single, cfg)[0].1;
        let res_full = simulate_rack_heat(&full_rack, cfg);
        let t_center = res_full.iter().find(|(idx, _)| *idx == 2).unwrap().1;
        let t_edge = res_full.iter().find(|(idx, _)| *idx == 0).unwrap().1;

        assert!(t_center < t_single, "full rack should burn out faster than single module");
        assert!(t_center < t_edge, "center rack module should burn out faster than edge module");
    }
}
