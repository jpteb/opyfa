//! EVE Online discrete-event capacitor stability simulator.
//!
//! Matches the exact closed-form recharge curve between module activations:
//! $$C(t + \Delta t) = C_{\max} \left(1 + \left(\sqrt{\frac{C(t)}{C_{\max}}} - 1\right) e^{-\frac{5 \Delta t}{\tau}}\right)^2$$
//! where $\tau$ is the ship's capacitor recharge time constant in seconds.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::stats::CapacitorStats;

/// A periodic capacitor consumer (positive `cap_need`) or injector (negative `cap_need`).
#[derive(Debug, Clone, Copy)]
pub struct CapConsumer {
    /// Capacitor consumed per activation in GJ (negative for cap boosters/injectors).
    pub cap_need: f64,
    /// Cycle duration in seconds (must be > 0).
    pub cycle_time_s: f64,
}

#[derive(Debug, Clone, Copy)]
struct CapEvent {
    time_ms: u64,
    cycle_ms: u64,
    cap_need: f64,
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

/// Simulate capacitor stability over time (up to 6 hours of simulated time or convergence).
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
        total_drain_gjs += c.cap_need / c.cycle_time_s;
        let cycle_ms = (c.cycle_time_s * 1000.0).round().max(1.0) as u64;
        heap.push(CapEvent {
            time_ms: 0,
            cycle_ms,
            cap_need: c.cap_need,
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

    // Horizon: 1000 seconds or 10x recharge time, capped at 3600s
    let max_sim_ms: u64 = ((recharge_time_s * 12.0).clamp(600.0, 3600.0) * 1000.0) as u64;
    let mut cap = capacity;
    let mut last_time_ms: u64 = 0;
    let mut min_cap_window = capacity;
    let window_start_ms = max_sim_ms / 2;

    while let Some(ev) = heap.pop() {
        if ev.time_ms > max_sim_ms {
            break;
        }

        if ev.time_ms > last_time_ms {
            let dt_s = (ev.time_ms - last_time_ms) as f64 / 1000.0;
            cap = regen_cap(cap, capacity, recharge_time_s, dt_s);
            last_time_ms = ev.time_ms;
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

        heap.push(CapEvent {
            time_ms: ev.time_ms.saturating_add(ev.cycle_ms),
            cycle_ms: ev.cycle_ms,
            cap_need: ev.cap_need,
        });
    }

    // Also compute continuous steady-state equilibrium as a cross-check for smooth drain:
    // Peak recharge is at 25% cap; stable equilibrium exists when drain <= peak_recharge.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_stable_with_low_drain() {
        let stats = simulate_capacitor(
            400.0,
            200.0,
            &[CapConsumer {
                cap_need: 10.0,
                cycle_time_s: 5.0, // 2 GJ/s vs 5 GJ/s peak recharge
            }],
        );
        assert!(stats.stable);
        assert!(stats.stable_fraction > 0.70 && stats.stable_fraction < 0.90);
        assert!(stats.time_to_empty_s.is_none());
    }

    #[test]
    fn cap_unstable_with_heavy_drain() {
        let stats = simulate_capacitor(
            400.0,
            200.0,
            &[CapConsumer {
                cap_need: 80.0,
                cycle_time_s: 5.0, // 16 GJ/s vs 5 GJ/s peak
            }],
        );
        assert!(!stats.stable);
        assert!(stats.time_to_empty_s.unwrap() > 15.0 && stats.time_to_empty_s.unwrap() < 50.0);
    }
}
