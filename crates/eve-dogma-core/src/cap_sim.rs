//! EVE Online discrete-event capacitor stability simulator.
//!
//! Matches the exact closed-form recharge curve between module activations:
//! $$C(t + \Delta t) = C_{\max} \left(1 + \left(\sqrt{\frac{C(t)}{C_{\max}}} - 1\right) e^{-\frac{5 \Delta t}{\tau}}\right)^2$$
//! where $\tau$ is the ship's capacitor recharge time constant in seconds.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::stats::CapacitorStats;

/// A periodic capacitor consumer (positive `cap_need`) or injector/transfer (negative `cap_need`).
#[derive(Debug, Clone, Copy)]
pub struct CapConsumer {
    /// Capacitor consumed per activation in GJ (negative for cap boosters/transfers/nosferatu).
    pub cap_need: f64,
    /// Cycle duration in seconds (must be > 0).
    pub cycle_time_s: f64,
    /// Shots before reload (`0` = infinite / no reload).
    pub clip_size: u32,
    /// Reload duration in seconds applied after `clip_size` shots.
    pub reload_time_s: f64,
    /// True for Capacitor Boosters (wait until cap drops instead of wasting charges at 100% cap).
    pub is_injector: bool,
}

impl CapConsumer {
    pub fn new(cap_need: f64, cycle_time_s: f64) -> Self {
        Self {
            cap_need,
            cycle_time_s,
            clip_size: 0,
            reload_time_s: 0.0,
            is_injector: false,
        }
    }

    pub fn injector(cap_bonus: f64, cycle_time_s: f64, clip_size: u32, reload_time_s: f64) -> Self {
        Self {
            cap_need: -cap_bonus.abs(),
            cycle_time_s,
            clip_size: clip_size.max(1),
            reload_time_s: reload_time_s.max(0.0),
            is_injector: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CapEvent {
    time_ms: u64,
    cycle_ms: u64,
    cap_need: f64,
    shot: u32,
    clip_size: u32,
    reload_ms: u64,
    is_injector: bool,
}

impl PartialEq for CapEvent {
    fn eq(&self, other: &Self) -> bool {
        self.time_ms == other.time_ms && self.cap_need.to_bits() == other.cap_need.to_bits()
    }
}
impl Eq for CapEvent {}

impl PartialOrd for CapEvent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CapEvent {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by earliest activation time; on ties, process drains (>0) before
        // incoming cap transfers/injections (<0) so synchronized cap-chain pulses
        // don't artificially clip against 100% max capacitor.
        other
            .time_ms
            .cmp(&self.time_ms)
            .then_with(|| {
                self.cap_need
                    .partial_cmp(&other.cap_need)
                    .unwrap_or(Ordering::Equal)
            })
    }
}

/// Exact EVE capacitor regeneration over `dt_s` seconds from `current_cap`.
#[inline]
fn regen_cap(current_cap: f64, max_cap: f64, tau_s: f64, dt_s: f64) -> f64 {
    if max_cap <= 0.0 || tau_s <= 0.0 || dt_s <= 0.0 {
        return current_cap.clamp(0.0, max_cap);
    }
    let ratio = (current_cap / max_cap).clamp(0.0, 1.0);
    let inner = 1.0 + (ratio.sqrt() - 1.0) * (-5.0 * dt_s / tau_s).exp();
    (max_cap * inner * inner).clamp(0.0, max_cap)
}

#[inline]
fn schedule_next(heap: &mut BinaryHeap<CapEvent>, mut ev: CapEvent, now_ms: u64) {
    let mut next_ms = now_ms.saturating_add(ev.cycle_ms);
    if ev.clip_size > 0 {
        ev.shot += 1;
        if ev.shot >= ev.clip_size {
            ev.shot = 0;
            next_ms = next_ms.saturating_add(ev.reload_ms);
        }
    }
    ev.time_ms = next_ms;
    heap.push(ev);
}

/// Simulate capacitor stability over time (up to 1 hour of simulated time).
pub fn simulate_capacitor(
    capacity: f64,
    recharge_time_s: f64,
    consumers: &[CapConsumer],
) -> CapacitorStats {
    let peak_recharge_gjs = if recharge_time_s > 0.0 {
        2.5 * capacity / recharge_time_s
    } else {
        0.0
    };

    let mut total_drain_gjs = 0.0;
    let mut heap = BinaryHeap::new();

    for c in consumers {
        if c.cycle_time_s <= 0.0 || c.cap_need.abs() <= 1e-9 {
            continue;
        }
        if c.clip_size > 0 && c.reload_time_s > 0.0 {
            let shots = c.clip_size as f64;
            let total_clip_s = shots * c.cycle_time_s + c.reload_time_s;
            total_drain_gjs += (c.cap_need * shots) / total_clip_s;
        } else {
            total_drain_gjs += c.cap_need / c.cycle_time_s;
        }
        let cycle_ms = (c.cycle_time_s * 1000.0).round().max(1.0) as u64;
        let reload_ms = (c.reload_time_s.max(0.0) * 1000.0).round() as u64;
        heap.push(CapEvent {
            time_ms: 0,
            cycle_ms,
            cap_need: c.cap_need,
            shot: 0,
            clip_size: c.clip_size,
            reload_ms,
            is_injector: c.is_injector,
        });
    }

    let peak_delta_gjs = peak_recharge_gjs - total_drain_gjs;

    if heap.is_empty() || capacity <= 0.0 {
        return CapacitorStats {
            capacity,
            recharge_time_s,
            peak_recharge_gjs,
            total_drain_gjs,
            peak_delta_gjs,
            stable: capacity > 0.0,
            stable_fraction: if capacity > 0.0 { 1.0 } else { 0.0 },
            time_to_empty_s: None,
        };
    }

    // Horizon: 12x recharge time, clamped between 600s and 3600s
    let max_sim_ms: u64 = ((recharge_time_s * 12.0).clamp(600.0, 3600.0) * 1000.0) as u64;
    let mut cap = capacity;
    let mut last_time_ms: u64 = 0;
    let mut min_cap_window = capacity;
    let window_start_ms = max_sim_ms / 2;
    let mut awaiting_injectors: Vec<CapEvent> = Vec::new();

    while let Some(ev) = heap.pop() {
        if ev.time_ms > max_sim_ms {
            break;
        }

        if ev.time_ms > last_time_ms {
            let dt_s = (ev.time_ms - last_time_ms) as f64 / 1000.0;
            cap = regen_cap(cap, capacity, recharge_time_s, dt_s);
            last_time_ms = ev.time_ms;
        }

        // Pyfa-style Capacitor Booster logic: postpone injector if firing would overshoot max cap
        if ev.is_injector && cap - ev.cap_need > capacity {
            awaiting_injectors.push(ev);
            continue;
        }

        // Before applying a drain larger than current cap, fire awaiting injectors to cover it
        if ev.cap_need > cap && cap < capacity {
            while !awaiting_injectors.is_empty() && ev.cap_need > cap && cap < capacity {
                let needed = (ev.cap_need - cap).min(capacity - cap);
                // Prefer smallest injector that covers `needed`, else largest available injector
                let best_idx = awaiting_injectors
                    .iter()
                    .enumerate()
                    .filter(|(_, inj)| -inj.cap_need >= needed)
                    .min_by(|(_, a), (_, b)| {
                        (-a.cap_need)
                            .partial_cmp(&(-b.cap_need))
                            .unwrap_or(Ordering::Equal)
                    })
                    .or_else(|| {
                        awaiting_injectors.iter().enumerate().max_by(|(_, a), (_, b)| {
                            (-a.cap_need)
                                .partial_cmp(&(-b.cap_need))
                                .unwrap_or(Ordering::Equal)
                        })
                    })
                    .map(|(i, _)| i);

                let Some(idx) = best_idx else {
                    break;
                };
                let inj = awaiting_injectors.swap_remove(idx);
                cap = (cap - inj.cap_need).min(capacity);
                schedule_next(&mut heap, inj, ev.time_ms);
            }
        }

        cap -= ev.cap_need;
        if cap > capacity {
            cap = capacity;
        }

        if cap < 0.0 {
            return CapacitorStats {
                capacity,
                recharge_time_s,
                peak_recharge_gjs,
                total_drain_gjs,
                peak_delta_gjs,
                stable: false,
                stable_fraction: 0.0,
                time_to_empty_s: Some(ev.time_ms as f64 / 1000.0),
            };
        }

        if ev.time_ms >= window_start_ms && cap < min_cap_window {
            min_cap_window = cap;
        }

        // After spending cap, fire any awaiting injector that fits cleanly without overshooting
        while !awaiting_injectors.is_empty() && cap < capacity {
            let room = capacity - cap;
            let best_idx = awaiting_injectors
                .iter()
                .enumerate()
                .filter(|(_, inj)| -inj.cap_need <= room)
                .max_by(|(_, a), (_, b)| {
                    (-a.cap_need)
                        .partial_cmp(&(-b.cap_need))
                        .unwrap_or(Ordering::Equal)
                })
                .map(|(i, _)| i);

            let Some(idx) = best_idx else {
                break;
            };
            let inj = awaiting_injectors.swap_remove(idx);
            cap = (cap - inj.cap_need).min(capacity);
            schedule_next(&mut heap, inj, ev.time_ms);
        }

        schedule_next(&mut heap, ev, ev.time_ms);
    }

    let stable_fraction = (min_cap_window / capacity).clamp(0.0, 1.0);

    CapacitorStats {
        capacity,
        recharge_time_s,
        peak_recharge_gjs,
        total_drain_gjs,
        peak_delta_gjs,
        stable: true,
        stable_fraction,
        time_to_empty_s: None,
    }
}

/// Simulate capacitor over `[0, max_time_s]` and return sampled `(time_s, cap_gj)` points
/// (including discrete drains, closed-form recharge curves, and cap booster injections/reloads).
pub fn simulate_capacitor_trace(
    capacity: f64,
    recharge_time_s: f64,
    consumers: &[CapConsumer],
    max_time_s: f64,
    steps: usize,
) -> Vec<(f64, f64)> {
    let steps = steps.clamp(20, 600);
    let max_time_s = max_time_s.max(1.0);
    if capacity <= 0.0 {
        return (0..=steps)
            .map(|i| (max_time_s * (i as f64) / (steps as f64), 0.0))
            .collect();
    }

    let mut heap = BinaryHeap::new();
    for c in consumers {
        if c.cycle_time_s <= 0.0 || c.cap_need.abs() <= 1e-9 {
            continue;
        }
        let cycle_ms = (c.cycle_time_s * 1000.0).round().max(1.0) as u64;
        let reload_ms = (c.reload_time_s.max(0.0) * 1000.0).round() as u64;
        heap.push(CapEvent {
            time_ms: 0,
            cycle_ms,
            cap_need: c.cap_need,
            shot: 0,
            clip_size: c.clip_size,
            reload_ms,
            is_injector: c.is_injector,
        });
    }

    if heap.is_empty() {
        return (0..=steps)
            .map(|i| (max_time_s * (i as f64) / (steps as f64), capacity))
            .collect();
    }

    let mut cap = capacity;
    let mut last_time_ms: u64 = 0;
    let mut awaiting_injectors: Vec<CapEvent> = Vec::new();
    let mut points = Vec::with_capacity(steps + 1);
    let mut depleted = false;

    for i in 0..=steps {
        let target_s = max_time_s * (i as f64) / (steps as f64);
        let target_ms = (target_s * 1000.0).round() as u64;

        if depleted {
            points.push((target_s, 0.0));
            continue;
        }

        while let Some(&top) = heap.peek() {
            if top.time_ms > target_ms {
                break;
            }
            let ev = heap.pop().unwrap();
            if ev.time_ms > last_time_ms {
                let dt_s = (ev.time_ms - last_time_ms) as f64 / 1000.0;
                cap = regen_cap(cap, capacity, recharge_time_s, dt_s);
                last_time_ms = ev.time_ms;
            }

            if ev.is_injector && cap - ev.cap_need > capacity {
                awaiting_injectors.push(ev);
                continue;
            }

            if ev.cap_need > cap && cap < capacity {
                while !awaiting_injectors.is_empty() && ev.cap_need > cap && cap < capacity {
                    let needed = (ev.cap_need - cap).min(capacity - cap);
                    let best_idx = awaiting_injectors
                        .iter()
                        .enumerate()
                        .filter(|(_, inj)| -inj.cap_need >= needed)
                        .min_by(|(_, a), (_, b)| {
                            (-a.cap_need)
                                .partial_cmp(&(-b.cap_need))
                                .unwrap_or(Ordering::Equal)
                        })
                        .or_else(|| {
                            awaiting_injectors.iter().enumerate().max_by(|(_, a), (_, b)| {
                                (-a.cap_need)
                                    .partial_cmp(&(-b.cap_need))
                                    .unwrap_or(Ordering::Equal)
                            })
                        })
                        .map(|(idx, _)| idx);
                    let Some(idx) = best_idx else { break };
                    let inj = awaiting_injectors.swap_remove(idx);
                    cap = (cap - inj.cap_need).min(capacity);
                    schedule_next(&mut heap, inj, ev.time_ms);
                }
            }

            cap -= ev.cap_need;
            if cap > capacity {
                cap = capacity;
            }
            if cap < 0.0 {
                cap = 0.0;
                depleted = true;
                break;
            }

            while !awaiting_injectors.is_empty() && cap < capacity {
                let room = capacity - cap;
                let best_idx = awaiting_injectors
                    .iter()
                    .enumerate()
                    .filter(|(_, inj)| -inj.cap_need <= room)
                    .max_by(|(_, a), (_, b)| {
                        (-a.cap_need)
                            .partial_cmp(&(-b.cap_need))
                            .unwrap_or(Ordering::Equal)
                    })
                    .map(|(idx, _)| idx);
                let Some(idx) = best_idx else { break };
                let inj = awaiting_injectors.swap_remove(idx);
                cap = (cap - inj.cap_need).min(capacity);
                schedule_next(&mut heap, inj, ev.time_ms);
            }

            schedule_next(&mut heap, ev, ev.time_ms);
        }

        if depleted {
            points.push((target_s, 0.0));
        } else {
            if target_ms > last_time_ms {
                let dt_s = (target_ms - last_time_ms) as f64 / 1000.0;
                cap = regen_cap(cap, capacity, recharge_time_s, dt_s);
                last_time_ms = target_ms;
            }
            points.push((target_s, cap.clamp(0.0, capacity)));
        }
    }

    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_stable_with_low_drain() {
        let stats = simulate_capacitor(400.0, 200.0, &[CapConsumer::new(10.0, 5.0)]);
        assert!(stats.stable);
        assert!(stats.stable_fraction > 0.70 && stats.stable_fraction < 0.90);
        assert!(stats.time_to_empty_s.is_none());
    }

    #[test]
    fn cap_unstable_with_heavy_drain() {
        let stats = simulate_capacitor(400.0, 200.0, &[CapConsumer::new(80.0, 5.0)]);
        assert!(!stats.stable);
        assert!(stats.time_to_empty_s.unwrap() > 15.0 && stats.time_to_empty_s.unwrap() < 50.0);
    }

    #[test]
    fn cap_booster_stabilizes_heavy_drain_including_reload() {
        // 100 GJ / 5s = 20 GJ/s drain on a 1500 GJ / 300s ship (peak recharge 12.5 GJ/s) -> unstable solo
        let solo = simulate_capacitor(1500.0, 300.0, &[CapConsumer::new(100.0, 5.0)]);
        assert!(!solo.stable);

        // Add Cap Booster injecting 800 GJ every 12s, 2 shots per clip + 10s reload
        // Avg injection = 1600 / (2*12 + 10) = 47.06 GJ/s >> 20 GJ/s drain -> cap stable!
        let boosted = simulate_capacitor(
            1500.0,
            300.0,
            &[
                CapConsumer::new(100.0, 5.0),
                CapConsumer::injector(800.0, 12.0, 2, 10.0),
            ],
        );
        assert!(boosted.stable, "Cap booster should stabilize capacitor");
        assert!(boosted.peak_delta_gjs > solo.peak_delta_gjs + 40.0);
    }
}
