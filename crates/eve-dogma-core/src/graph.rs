//! EVE Online Fit Graph calculation engine (Pyfa-style Applied DPS, Volley, Application %,
//! Cumulative Damage over Time with reloads & Triglavian spool-up, Time to Kill, and Capacitor).

use serde::{Deserialize, Serialize};

use crate::cap_sim::{simulate_capacitor_trace, CapConsumer};
use crate::stats::ShipStats;

/// Which Y-axis metric to plot on the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphKind {
    /// Applied DPS (HP/s) accounting for turret tracking/falloff, missile sig/vel/range, drones, and EWAR.
    AppliedDps,
    /// Applied Volley / Alpha (HP).
    AppliedVolley,
    /// Damage application efficiency (% of ideal sheet DPS).
    ApplicationEfficiency,
    /// Cumulative damage dealt over time (HP vs Time in seconds, including reloads & spool-up).
    CumulativeDamage,
    /// Time to Kill (seconds) against the target's HP/resists/tank.
    TimeToKill,
    /// Capacitor percentage (%) over time (seconds) from discrete-event simulation.
    CapacitorPct,
    /// Capacitor absolute energy (GJ) over time (seconds).
    CapacitorGj,
}

/// Which independent X-axis variable to sweep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphXAxis {
    /// Distance between ships in kilometers.
    DistanceKm,
    /// Target ship velocity in m/s.
    TargetSpeedMs,
    /// Target ship signature radius in meters.
    TargetSigM,
    /// Elapsed combat time in seconds.
    TimeS,
}

/// Configurable target & engagement parameters for graph evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphTargetProfile {
    /// Target signature radius in meters.
    pub sig_radius_m: f64,
    /// Target velocity in m/s.
    pub velocity_ms: f64,
    /// Target movement angle in degrees (0° = straight toward/away, 90° = full transversal orbit).
    #[serde(default = "default_angle")]
    pub angle_deg: f64,
    /// Attacker velocity in m/s (default 0).
    #[serde(default)]
    pub attacker_velocity_ms: f64,
    /// Attacker movement angle in degrees (default 0).
    #[serde(default)]
    pub attacker_angle_deg: f64,
    /// Fixed engagement distance in km (used when X axis is Speed, Signature, or Time).
    #[serde(default = "default_distance_km")]
    pub distance_km: f64,
    /// Whether to apply target EM/Thermal/Kinetic/Explosive resistances to Applied DPS/Volley/Damage.
    #[serde(default)]
    pub use_target_resists: bool,
    /// Target resistance fractions (0.0 = 0% resist, 0.75 = 75% resist) used when `use_target_resists` is true.
    #[serde(default)]
    pub resist_em: f64,
    #[serde(default)]
    pub resist_thermal: f64,
    #[serde(default)]
    pub resist_kinetic: f64,
    #[serde(default)]
    pub resist_explosive: f64,
    /// Target raw HP layers for Time-to-Kill (if all zero, falls back to `target_ehp`).
    #[serde(default)]
    pub shield_hp: f64,
    #[serde(default)]
    pub armor_hp: f64,
    #[serde(default)]
    pub hull_hp: f64,
    /// Optional per-layer resistances [em, thermal, kinetic, explosive] for exact fit-vs-fit TTK.
    #[serde(default)]
    pub shield_resists: Option<[f64; 4]>,
    #[serde(default)]
    pub armor_resists: Option<[f64; 4]>,
    #[serde(default)]
    pub hull_resists: Option<[f64; 4]>,
    /// Target effective HP fallback (used when layer HPs aren't specified).
    #[serde(default = "default_target_ehp")]
    pub target_ehp: f64,
    /// Target sustained active tank + passive regen in raw HP/s (or EHP/s when using fallback).
    #[serde(default)]
    pub target_tank_ehps: f64,
    /// Apply the attacker fit's own active Webs, Grapplers, and Target Painters at distance `d`.
    #[serde(default = "default_true")]
    pub apply_fit_ewar: bool,
    /// Include weapon reload times in sustained DPS & Time-series graphs.
    #[serde(default = "default_true")]
    pub include_reloads: bool,
}

fn default_angle() -> f64 {
    90.0
}
fn default_distance_km() -> f64 {
    15.0
}
fn default_target_ehp() -> f64 {
    25_000.0
}
fn default_true() -> bool {
    true
}

/// Request payload to evaluate one or more fits into plottable graph series.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphRequest {
    pub kind: GraphKind,
    pub x_axis: GraphXAxis,
    pub x_min: f64,
    pub x_max: f64,
    #[serde(default = "default_steps")]
    pub steps: usize,
    pub target: GraphTargetProfile,
}

fn default_steps() -> usize {
    160
}

/// One plotted curve for a single fit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphSeries {
    pub fit_id: String,
    pub fit_name: String,
    pub ship_name: String,
    pub ideal_dps: f64,
    pub ideal_volley: f64,
    pub max_weapon_range_km: f64,
    pub cap_stable: bool,
    pub cap_stable_pct: f64,
    pub cap_time_to_empty_s: Option<f64>,
    pub ewar_summary: Vec<String>,
    /// Sampled X values.
    pub xs: Vec<f64>,
    /// Sampled Y values (`None` denotes unbreakable / out-of-range gap for TTK).
    pub ys: Vec<Option<f64>>,
}

/// Solved per-weapon combat profile extracted directly from `DogmaEngine`.
#[derive(Debug, Clone)]
pub enum WeaponProfile {
    Turret {
        em: f64,
        thermal: f64,
        kinetic: f64,
        explosive: f64,
        /// Current spool multiplier already baked into em/th/ki/ex (for dividing out in Time ramp)
        baked_spool_mult: f64,
        spool_per_cycle: f64,
        spool_max: f64,
        cycle_time_s: f64,
        clip_size: u32,
        reload_time_s: f64,
        optimal_m: f64,
        falloff_m: f64,
        tracking: f64,
    },
    Missile {
        em: f64,
        thermal: f64,
        kinetic: f64,
        explosive: f64,
        cycle_time_s: f64,
        clip_size: u32,
        reload_time_s: f64,
        velocity_ms: f64,
        flight_time_s: f64,
        explosion_radius_m: f64,
        explosion_velocity_ms: f64,
        drf: f64,
    },
    Drone {
        em: f64,
        thermal: f64,
        kinetic: f64,
        explosive: f64,
        cycle_time_s: f64,
        optimal_m: f64,
        falloff_m: f64,
        tracking: f64,
        mwd_speed_ms: f64,
        orbit_speed_ms: f64,
        orbit_range_m: f64,
        control_range_m: f64,
    },
    Smartbomb {
        em: f64,
        thermal: f64,
        kinetic: f64,
        explosive: f64,
        cycle_time_s: f64,
        range_m: f64,
    },
}

/// Active offensive EWAR module on the attacker fit that improves damage application in range.
#[derive(Debug, Clone)]
pub enum OffensiveEwar {
    Web {
        name: String,
        /// Negative speed factor percentage (e.g., -60.0 for Stasis Webifier II).
        speed_factor_pct: f64,
        optimal_m: f64,
        falloff_m: f64,
        is_grappler: bool,
    },
    TargetPainter {
        name: String,
        /// Positive signature radius bonus percentage (e.g., +30.0).
        sig_bonus_pct: f64,
        optimal_m: f64,
        falloff_m: f64,
    },
}

/// Complete solved combat & capacitor profile for a fit, extracted directly by `DogmaEngine`.
#[derive(Debug, Clone)]
pub struct FitCombatProfile {
    pub fit_id: String,
    pub fit_name: String,
    pub ship_name: String,
    pub stats: ShipStats,
    pub weapons: Vec<WeaponProfile>,
    pub ewar: Vec<OffensiveEwar>,
    pub cap_consumers: Vec<CapConsumer>,
    pub max_weapon_range_m: f64,
}

#[inline]
fn stacking_penalty(rank: usize) -> f64 {
    let x = (rank as f64) / 2.67;
    (-x * x).exp()
}

/// Exact EVE turret hit chance `C` (CCP post-2016 unified tracking formula).
#[inline]
pub fn turret_hit_chance(
    distance_m: f64,
    transversal_ms: f64,
    tracking: f64,
    target_sig_m: f64,
    optimal_m: f64,
    falloff_m: f64,
) -> f64 {
    let d = distance_m.max(1.0);
    let sig = target_sig_m.max(1.0);

    let tracking_term = if tracking > 0.0 && transversal_ms > 0.0 {
        let angular = transversal_ms / d;
        let ratio = (angular / tracking) * (40_000.0 / sig);
        ratio * ratio
    } else {
        0.0
    };

    let range_term = if distance_m > optimal_m {
        if falloff_m > 0.0 {
            let over = (distance_m - optimal_m) / falloff_m;
            over * over
        } else {
            return 0.0;
        }
    } else {
        0.0
    };

    let exponent = tracking_term + range_term;
    if exponent > 80.0 {
        0.0
    } else {
        0.5_f64.powf(exponent)
    }
}

/// Exact EVE expected turret damage multiplier given hit chance `c` (including 1% wrecking shots = 3x).
#[inline]
pub fn turret_expected_damage_mult(hit_chance: f64) -> f64 {
    let c = hit_chance.clamp(0.0, 1.0);
    if c <= 0.01 {
        3.0 * c
    } else {
        0.03 + (c - 0.01) * (0.99 + c) * 0.5
    }
}

/// Exact EVE missile range probability factor (fractional flight time interpolation).
#[inline]
pub fn missile_range_factor(distance_m: f64, velocity_ms: f64, flight_time_s: f64) -> f64 {
    if velocity_ms <= 0.0 || flight_time_s <= 0.0 {
        return 0.0;
    }
    let full_sec = flight_time_s.floor();
    let frac = flight_time_s - full_sec;
    let guaranteed_m = full_sec * velocity_ms;
    let max_m = (full_sec + 1.0) * velocity_ms;

    if distance_m <= guaranteed_m {
        1.0
    } else if frac > 1e-6 && distance_m <= max_m {
        frac
    } else {
        0.0
    }
}

/// Exact EVE missile damage application factor (CCP explosion radius / explosion velocity / DRF formula).
#[inline]
pub fn missile_damage_factor(
    target_sig_m: f64,
    target_vel_ms: f64,
    explosion_radius_m: f64,
    explosion_velocity_ms: f64,
    drf: f64,
) -> f64 {
    let e = explosion_radius_m.max(1.0);
    let ve = explosion_velocity_ms.max(1.0);
    let s = target_sig_m.max(1.0);
    let vt = target_vel_ms.max(0.0);

    let sig_factor = s / e;
    if vt <= 1e-6 {
        return sig_factor.min(1.0);
    }

    let vel_ratio = (s / e) * (ve / vt);
    let drf_exp = drf.clamp(0.2, 2.0);
    let vel_factor = vel_ratio.powf(drf_exp);
    1.0_f64.min(sig_factor).min(vel_factor).max(0.0)
}

/// Compute effective `(target_vel_ms, target_sig_m)` at `distance_m` after applying fit's active EWAR.
fn effective_target_at_distance(
    ewar: &[OffensiveEwar],
    base_vel_ms: f64,
    base_sig_m: f64,
    distance_m: f64,
    apply_ewar: bool,
) -> (f64, f64) {
    if !apply_ewar || ewar.is_empty() {
        return (base_vel_ms, base_sig_m);
    }

    let mut web_strengths: Vec<f64> = Vec::new();
    let mut paint_bonuses: Vec<f64> = Vec::new();

    for e in ewar {
        match e {
            OffensiveEwar::Web {
                speed_factor_pct,
                optimal_m,
                falloff_m,
                is_grappler,
                ..
            } => {
                let atten = if distance_m <= *optimal_m {
                    1.0
                } else if *falloff_m > 0.0 {
                    if *is_grappler {
                        // EVE Heavy Stasis Grappler: linear falloff across optimal..optimal+falloff
                        (1.0 - (distance_m - *optimal_m) / *falloff_m).clamp(0.0, 1.0)
                    } else {
                        let over = (distance_m - *optimal_m) / *falloff_m;
                        if over > 6.0 { 0.0 } else { 0.5_f64.powf(over * over) }
                    }
                } else {
                    0.0
                };
                let eff = speed_factor_pct.abs() * atten;
                if eff > 1e-4 {
                    web_strengths.push(eff);
                }
            }
            OffensiveEwar::TargetPainter {
                sig_bonus_pct,
                optimal_m,
                falloff_m,
                ..
            } => {
                let atten = if distance_m <= *optimal_m {
                    1.0
                } else if *falloff_m > 0.0 {
                    let over = (distance_m - *optimal_m) / *falloff_m;
                    if over > 6.0 { 0.0 } else { 0.5_f64.powf(over * over) }
                } else {
                    0.0
                };
                let eff = sig_bonus_pct.abs() * atten;
                if eff > 1e-4 {
                    paint_bonuses.push(eff);
                }
            }
        }
    }

    web_strengths.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    paint_bonuses.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));

    let mut vel = base_vel_ms;
    for (rank, pct) in web_strengths.into_iter().enumerate() {
        let factor = (pct / 100.0) * stacking_penalty(rank);
        vel *= (1.0 - factor).max(0.0);
    }

    let mut sig = base_sig_m;
    for (rank, pct) in paint_bonuses.into_iter().enumerate() {
        let factor = (pct / 100.0) * stacking_penalty(rank);
        sig *= 1.0 + factor;
    }

    (vel, sig)
}

#[inline]
fn apply_resists(em: f64, th: f64, ki: f64, ex: f64, resists: [f64; 4]) -> f64 {
    em * (1.0 - resists[0].clamp(0.0, 0.999))
        + th * (1.0 - resists[1].clamp(0.0, 0.999))
        + ki * (1.0 - resists[2].clamp(0.0, 0.999))
        + ex * (1.0 - resists[3].clamp(0.0, 0.999))
}

/// Compute applied `[em, th, ki, ex]` DPS & volley for a single weapon at a given engagement point.
fn weapon_applied_components(
    w: &WeaponProfile,
    distance_m: f64,
    eff_target_vel_ms: f64,
    eff_target_sig_m: f64,
    transversal_ms: f64,
    include_reloads: bool,
) -> ([f64; 4], [f64; 4]) {
    let (raw, cycle_s, clip_size, reload_s, mult) = match w {
        WeaponProfile::Turret {
            em,
            thermal,
            kinetic,
            explosive,
            cycle_time_s,
            clip_size,
            reload_time_s,
            optimal_m,
            falloff_m,
            tracking,
            ..
        } => {
            let hc = turret_hit_chance(
                distance_m,
                transversal_ms,
                *tracking,
                eff_target_sig_m,
                *optimal_m,
                *falloff_m,
            );
            let m = turret_expected_damage_mult(hc);
            (
                [*em, *thermal, *kinetic, *explosive],
                *cycle_time_s,
                *clip_size,
                *reload_time_s,
                m,
            )
        }
        WeaponProfile::Missile {
            em,
            thermal,
            kinetic,
            explosive,
            cycle_time_s,
            clip_size,
            reload_time_s,
            velocity_ms,
            flight_time_s,
            explosion_radius_m,
            explosion_velocity_ms,
            drf,
        } => {
            let rf = missile_range_factor(distance_m, *velocity_ms, *flight_time_s);
            let df = if rf > 0.0 {
                missile_damage_factor(
                    eff_target_sig_m,
                    eff_target_vel_ms,
                    *explosion_radius_m,
                    *explosion_velocity_ms,
                    *drf,
                )
            } else {
                0.0
            };
            (
                [*em, *thermal, *kinetic, *explosive],
                *cycle_time_s,
                *clip_size,
                *reload_time_s,
                rf * df,
            )
        }
        WeaponProfile::Drone {
            em,
            thermal,
            kinetic,
            explosive,
            cycle_time_s,
            optimal_m,
            falloff_m,
            tracking,
            mwd_speed_ms,
            orbit_speed_ms,
            orbit_range_m,
            control_range_m,
        } => {
            if distance_m > *control_range_m {
                return ([0.0; 4], [0.0; 4]);
            }
            // If target moves faster than drone MWD speed, drones cannot keep up
            if *mwd_speed_ms > 0.0 && eff_target_vel_ms > *mwd_speed_ms {
                return ([0.0; 4], [0.0; 4]);
            }
            // Engaged drone orbits target at ~orbit_range_m; relative transversal is approx orbit/target speed
            let engage_d = orbit_range_m.max(500.0).min(optimal_m.max(1000.0));
            let rel_trans = if eff_target_vel_ms > *orbit_speed_ms && *orbit_speed_ms > 0.0 {
                // Chasing with MWD, lower transversal
                eff_target_vel_ms * 0.25
            } else {
                orbit_speed_ms.max(eff_target_vel_ms * 0.5)
            };
            let hc = turret_hit_chance(
                engage_d,
                rel_trans,
                *tracking,
                eff_target_sig_m,
                *optimal_m,
                *falloff_m,
            );
            let m = turret_expected_damage_mult(hc);
            ([*em, *thermal, *kinetic, *explosive], *cycle_time_s, 0, 0.0, m)
        }
        WeaponProfile::Smartbomb {
            em,
            thermal,
            kinetic,
            explosive,
            cycle_time_s,
            range_m,
        } => {
            let m = if distance_m <= *range_m { 1.0 } else { 0.0 };
            ([*em, *thermal, *kinetic, *explosive], *cycle_time_s, 0, 0.0, m)
        }
    };

    if cycle_s <= 0.0 || mult <= 0.0 {
        return ([0.0; 4], [0.0; 4]);
    }

    let eff_cycle_s = if include_reloads && clip_size > 0 && reload_s > 0.0 {
        cycle_s + reload_s / (clip_size as f64)
    } else {
        cycle_s
    };

    let volley = [raw[0] * mult, raw[1] * mult, raw[2] * mult, raw[3] * mult];
    let dps = [
        volley[0] / eff_cycle_s,
        volley[1] / eff_cycle_s,
        volley[2] / eff_cycle_s,
        volley[3] / eff_cycle_s,
    ];
    (dps, volley)
}

/// Evaluate total applied `[em, th, ki, ex]` DPS & Volley at `(distance_m, base_vel_ms, base_sig_m)`.
fn evaluate_point(
    profile: &FitCombatProfile,
    target: &GraphTargetProfile,
    distance_m: f64,
    base_vel_ms: f64,
    base_sig_m: f64,
) -> ([f64; 4], [f64; 4]) {
    let (eff_vel, eff_sig) = effective_target_at_distance(
        &profile.ewar,
        base_vel_ms,
        base_sig_m,
        distance_m,
        target.apply_fit_ewar,
    );

    let t_rad = target.angle_deg.to_radians();
    let a_rad = target.attacker_angle_deg.to_radians();
    let transversal = (eff_vel * t_rad.sin() - target.attacker_velocity_ms * a_rad.sin()).abs();

    let mut total_dps = [0.0; 4];
    let mut total_volley = [0.0; 4];

    for w in &profile.weapons {
        let (dps, vol) = weapon_applied_components(
            w,
            distance_m,
            eff_vel,
            eff_sig,
            transversal,
            target.include_reloads,
        );
        for i in 0..4 {
            total_dps[i] += dps[i];
            total_volley[i] += vol[i];
        }
    }

    (total_dps, total_volley)
}

/// Compute Time-to-Kill in seconds given applied `[em, th, ki, ex]` raw DPS and target profile.
fn compute_ttk_seconds(raw_dps: [f64; 4], target: &GraphTargetProfile) -> Option<f64> {
    let total_layer_hp = target.shield_hp + target.armor_hp + target.hull_hp;
    if total_layer_hp > 1.0 {
        let s_res = target.shield_resists.unwrap_or([
            target.resist_em,
            target.resist_thermal,
            target.resist_kinetic,
            target.resist_explosive,
        ]);
        let a_res = target.armor_resists.unwrap_or([
            target.resist_em,
            target.resist_thermal,
            target.resist_kinetic,
            target.resist_explosive,
        ]);
        let h_res = target.hull_resists.unwrap_or([
            target.resist_em,
            target.resist_thermal,
            target.resist_kinetic,
            target.resist_explosive,
        ]);

        // Weighted average effective DPS across target's shield/armor/hull EHP layers
        let eff_shield_dps = apply_resists(raw_dps[0], raw_dps[1], raw_dps[2], raw_dps[3], s_res);
        let eff_armor_dps = apply_resists(raw_dps[0], raw_dps[1], raw_dps[2], raw_dps[3], a_res);
        let eff_hull_dps = apply_resists(raw_dps[0], raw_dps[1], raw_dps[2], raw_dps[3], h_res);

        // Compute effective EHP & weighted applied DPS (accounting for target active tank EHP/s)
        let avg_s_mult = if raw_dps.iter().sum::<f64>() > 0.0 {
            eff_shield_dps / raw_dps.iter().sum::<f64>()
        } else {
            1.0
        };
        let avg_a_mult = if raw_dps.iter().sum::<f64>() > 0.0 {
            eff_armor_dps / raw_dps.iter().sum::<f64>()
        } else {
            1.0
        };
        let avg_h_mult = if raw_dps.iter().sum::<f64>() > 0.0 {
            eff_hull_dps / raw_dps.iter().sum::<f64>()
        } else {
            1.0
        };

        let raw_sum: f64 = raw_dps.iter().sum();
        if raw_sum <= 1e-6 {
            return None;
        }
        let ehp_s = if avg_s_mult > 1e-4 { target.shield_hp / avg_s_mult } else { 0.0 };
        let ehp_a = if avg_a_mult > 1e-4 { target.armor_hp / avg_a_mult } else { 0.0 };
        let ehp_h = if avg_h_mult > 1e-4 { target.hull_hp / avg_h_mult } else { 0.0 };
        let total_ehp_vs_fit = ehp_s + ehp_a + ehp_h;
        let net_dps = raw_sum - target.target_tank_ehps;
        if net_dps <= 0.05 {
            return None;
        }
        let ttk = total_ehp_vs_fit / net_dps;
        return if ttk.is_finite() && ttk <= 3600.0 {
            Some(ttk)
        } else {
            None
        };
    }

    // Fallback: preset EHP + single resist profile
    let resists = if target.use_target_resists {
        [
            target.resist_em,
            target.resist_thermal,
            target.resist_kinetic,
            target.resist_explosive,
        ]
    } else {
        [0.0; 4]
    };
    let eff_dps = apply_resists(raw_dps[0], raw_dps[1], raw_dps[2], raw_dps[3], resists);
    let net_dps = eff_dps - target.target_tank_ehps;
    if net_dps <= 0.05 || target.target_ehp <= 0.0 {
        return None;
    }
    let ttk = target.target_ehp / net_dps;
    if ttk.is_finite() && ttk <= 3600.0 {
        Some(ttk)
    } else {
        None
    }
}

/// Discrete-event damage timeline over `[0, max_time_s]` (handles reloads, Triglavian spool-up,
/// missile flight delay, and drone travel time).
fn simulate_damage_over_time(
    profile: &FitCombatProfile,
    target: &GraphTargetProfile,
    max_time_s: f64,
    steps: usize,
    cumulative: bool,
) -> (Vec<f64>, Vec<Option<f64>>) {
    let steps = steps.clamp(20, 400);
    let max_time_s = max_time_s.max(5.0);
    let distance_m = target.distance_km.max(0.0) * 1000.0;

    let (eff_vel, eff_sig) = effective_target_at_distance(
        &profile.ewar,
        target.velocity_ms,
        target.sig_radius_m,
        distance_m,
        target.apply_fit_ewar,
    );
    let t_rad = target.angle_deg.to_radians();
    let a_rad = target.attacker_angle_deg.to_radians();
    let transversal = (eff_vel * t_rad.sin() - target.attacker_velocity_ms * a_rad.sin()).abs();

    let resists = if target.use_target_resists {
        [
            target.resist_em,
            target.resist_thermal,
            target.resist_kinetic,
            target.resist_explosive,
        ]
    } else {
        [0.0; 4]
    };

    // Collect every discrete damage hit `(impact_time_s, damage_hp)` up to `max_time_s`
    let mut hits: Vec<(f64, f64)> = Vec::new();

    for w in &profile.weapons {
        let (_, base_vol_vec) = weapon_applied_components(
            w,
            distance_m,
            eff_vel,
            eff_sig,
            transversal,
            false, // discrete reloads simulated explicitly below
        );
        let base_hit = apply_resists(
            base_vol_vec[0],
            base_vol_vec[1],
            base_vol_vec[2],
            base_vol_vec[3],
            resists,
        );
        if base_hit <= 1e-6 {
            continue;
        }

        match w {
            WeaponProfile::Turret {
                baked_spool_mult,
                spool_per_cycle,
                spool_max,
                cycle_time_s,
                clip_size,
                reload_time_s,
                ..
            } => {
                if *cycle_time_s <= 0.0 {
                    continue;
                }
                let unspooled_hit = base_hit / baked_spool_mult.max(1e-6);
                let mut t = 0.0;
                let mut shot_in_clip = 0u32;
                let mut spool_cycles = 0u32;
                let mut guard = 0u32;
                while t <= max_time_s && guard < 10_000 {
                    guard += 1;
                    let spool_bonus = if *spool_max > 0.0 && *spool_per_cycle > 0.0 {
                        ((spool_cycles as f64) * *spool_per_cycle).min(*spool_max)
                    } else {
                        0.0
                    };
                    hits.push((t, unspooled_hit * (1.0 + spool_bonus)));
                    spool_cycles += 1;
                    t += *cycle_time_s;
                    if target.include_reloads && *clip_size > 0 && *reload_time_s > 0.0 {
                        shot_in_clip += 1;
                        if shot_in_clip >= *clip_size {
                            shot_in_clip = 0;
                            spool_cycles = 0; // reload resets Triglavian spool!
                            t += *reload_time_s;
                        }
                    }
                }
            }
            WeaponProfile::Missile {
                cycle_time_s,
                clip_size,
                reload_time_s,
                velocity_ms,
                ..
            } => {
                if *cycle_time_s <= 0.0 {
                    continue;
                }
                let flight_delay = if *velocity_ms > 0.0 {
                    distance_m / *velocity_ms
                } else {
                    0.0
                };
                let mut t = 0.0;
                let mut shot_in_clip = 0u32;
                let mut guard = 0u32;
                while t + flight_delay <= max_time_s && guard < 10_000 {
                    guard += 1;
                    hits.push((t + flight_delay, base_hit));
                    t += *cycle_time_s;
                    if target.include_reloads && *clip_size > 0 && *reload_time_s > 0.0 {
                        shot_in_clip += 1;
                        if shot_in_clip >= *clip_size {
                            shot_in_clip = 0;
                            t += *reload_time_s;
                        }
                    }
                }
            }
            WeaponProfile::Drone {
                cycle_time_s,
                mwd_speed_ms,
                orbit_range_m,
                ..
            } => {
                if *cycle_time_s <= 0.0 {
                    continue;
                }
                let travel_s = if *mwd_speed_ms > 0.0 {
                    (distance_m - *orbit_range_m).max(0.0) / *mwd_speed_ms
                } else {
                    0.0
                };
                let mut t = travel_s;
                let mut guard = 0u32;
                while t <= max_time_s && guard < 10_000 {
                    guard += 1;
                    hits.push((t, base_hit));
                    t += *cycle_time_s;
                }
            }
            WeaponProfile::Smartbomb { cycle_time_s, .. } => {
                if *cycle_time_s <= 0.0 {
                    continue;
                }
                let mut t = 0.0;
                let mut guard = 0u32;
                while t <= max_time_s && guard < 10_000 {
                    guard += 1;
                    hits.push((t, base_hit));
                    t += *cycle_time_s;
                }
            }
        }
    }

    hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut xs = Vec::with_capacity(steps + 1);
    let mut ys = Vec::with_capacity(steps + 1);
    let mut cum_dmg = 0.0;
    let mut idx = 0usize;

    for i in 0..=steps {
        let t = max_time_s * (i as f64) / (steps as f64);
        while idx < hits.len() && hits[idx].0 <= t + 1e-6 {
            cum_dmg += hits[idx].1;
            idx += 1;
        }
        xs.push(t);
        if cumulative {
            ys.push(Some(cum_dmg));
        } else {
            // Average DPS up to time t (avoids spiky delta impulses while clearly showing reload dips & spool ramp!)
            ys.push(Some(if t > 0.5 { cum_dmg / t } else { 0.0 }));
        }
    }

    (xs, ys)
}

/// Evaluate a `GraphRequest` for a single solved `FitCombatProfile`.
pub fn evaluate_graph_series(profile: &FitCombatProfile, req: &GraphRequest) -> GraphSeries {
    let steps = req.steps.clamp(20, 400);
    let x_min = req.x_min.max(0.0);
    let x_max = req.x_max.max(x_min + 1.0);

    let ewar_summary: Vec<String> = profile
        .ewar
        .iter()
        .map(|e| match e {
            OffensiveEwar::Web {
                name,
                speed_factor_pct,
                optimal_m,
                falloff_m,
                ..
            } => {
                if *falloff_m > 0.0 {
                    format!(
                        "{name} ({:.0}% @ {:.1}+{:.1}km)",
                        speed_factor_pct,
                        optimal_m / 1000.0,
                        falloff_m / 1000.0
                    )
                } else {
                    format!("{name} ({:.0}% @ {:.1}km)", speed_factor_pct, optimal_m / 1000.0)
                }
            }
            OffensiveEwar::TargetPainter {
                name,
                sig_bonus_pct,
                optimal_m,
                falloff_m,
            } => format!(
                "{name} (+{:.0}% sig @ {:.0}+{:.0}km)",
                sig_bonus_pct,
                optimal_m / 1000.0,
                falloff_m / 1000.0
            ),
        })
        .collect();

    let (xs, ys) = match req.kind {
        GraphKind::CapacitorPct | GraphKind::CapacitorGj => {
            let cap_max = profile.stats.capacitor.capacity;
            let trace = simulate_capacitor_trace(
                cap_max,
                profile.stats.capacitor.recharge_time_s,
                &profile.cap_consumers,
                x_max,
                steps,
            );
            let mut xs = Vec::with_capacity(trace.len());
            let mut ys = Vec::with_capacity(trace.len());
            for (t, gj) in trace {
                xs.push(t);
                if req.kind == GraphKind::CapacitorPct {
                    let pct = if cap_max > 0.0 {
                        (gj / cap_max) * 100.0
                    } else {
                        0.0
                    };
                    ys.push(Some(pct));
                } else {
                    ys.push(Some(gj));
                }
            }
            (xs, ys)
        }
        GraphKind::CumulativeDamage => {
            simulate_damage_over_time(profile, &req.target, x_max, steps, true)
        }
        GraphKind::AppliedDps if req.x_axis == GraphXAxis::TimeS => {
            simulate_damage_over_time(profile, &req.target, x_max, steps, false)
        }
        _ => {
            let mut xs = Vec::with_capacity(steps + 1);
            let mut ys = Vec::with_capacity(steps + 1);
            let resists = if req.target.use_target_resists {
                [
                    req.target.resist_em,
                    req.target.resist_thermal,
                    req.target.resist_kinetic,
                    req.target.resist_explosive,
                ]
            } else {
                [0.0; 4]
            };

            for i in 0..=steps {
                let x = x_min + (x_max - x_min) * (i as f64) / (steps as f64);
                let (dist_m, vel_ms, sig_m) = match req.x_axis {
                    GraphXAxis::DistanceKm => (
                        x * 1000.0,
                        req.target.velocity_ms,
                        req.target.sig_radius_m,
                    ),
                    GraphXAxis::TargetSpeedMs => (
                        req.target.distance_km * 1000.0,
                        x,
                        req.target.sig_radius_m,
                    ),
                    GraphXAxis::TargetSigM => (
                        req.target.distance_km * 1000.0,
                        req.target.velocity_ms,
                        x.max(1.0),
                    ),
                    GraphXAxis::TimeS => (
                        req.target.distance_km * 1000.0,
                        req.target.velocity_ms,
                        req.target.sig_radius_m,
                    ),
                };

                let (raw_dps, raw_vol) =
                    evaluate_point(profile, &req.target, dist_m, vel_ms, sig_m);

                let y = match req.kind {
                    GraphKind::AppliedDps => Some(apply_resists(
                        raw_dps[0], raw_dps[1], raw_dps[2], raw_dps[3], resists,
                    )),
                    GraphKind::AppliedVolley => Some(apply_resists(
                        raw_vol[0], raw_vol[1], raw_vol[2], raw_vol[3], resists,
                    )),
                    GraphKind::ApplicationEfficiency => {
                        let applied = raw_dps.iter().sum::<f64>();
                        let ideal = profile.stats.offense.total_dps;
                        let eff = if ideal > 1e-6 {
                            (applied / ideal) * 100.0
                        } else {
                            0.0
                        };
                        Some(eff)
                    }
                    GraphKind::TimeToKill => compute_ttk_seconds(raw_dps, &req.target),
                    GraphKind::CumulativeDamage
                    | GraphKind::CapacitorPct
                    | GraphKind::CapacitorGj => Some(0.0),
                };

                xs.push(x);
                ys.push(y);
            }
            (xs, ys)
        }
    };

    GraphSeries {
        fit_id: profile.fit_id.clone(),
        fit_name: profile.fit_name.clone(),
        ship_name: profile.ship_name.clone(),
        ideal_dps: profile.stats.offense.total_dps,
        ideal_volley: profile.stats.offense.total_volley,
        max_weapon_range_km: (profile.max_weapon_range_m / 1000.0).max(10.0),
        cap_stable: profile.stats.capacitor.stable,
        cap_stable_pct: profile.stats.capacitor.stable_fraction * 100.0,
        cap_time_to_empty_s: profile.stats.capacitor.time_to_empty_s,
        ewar_summary,
        xs,
        ys,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turret_hit_chance_and_expected_mult_match_eve_curve() {
        // Stationary target within optimal -> C = 1.0, expected mult = 1.01505
        let c0 = turret_hit_chance(5000.0, 0.0, 0.2, 40.0, 10_000.0, 5_000.0);
        assert!((c0 - 1.0).abs() < 1e-9);
        let m0 = turret_expected_damage_mult(c0);
        assert!((m0 - 1.01505).abs() < 1e-6);

        // At optimal + 1*falloff -> C = 0.5
        let c1 = turret_hit_chance(15_000.0, 0.0, 0.2, 40.0, 10_000.0, 5_000.0);
        assert!((c1 - 0.5).abs() < 1e-9);

        // At optimal + 2*falloff -> C = 0.5^4 = 0.0625
        let c2 = turret_hit_chance(20_000.0, 0.0, 0.2, 40.0, 10_000.0, 5_000.0);
        assert!((c2 - 0.0625).abs() < 1e-9);
    }

    #[test]
    fn missile_damage_factor_scales_with_sig_and_speed() {
        // Battleship target (420m, 250 m/s) vs Torpedo (450m, 65 m/s, drf 0.944)
        let f_bs = missile_damage_factor(420.0, 250.0, 450.0, 65.0, 0.944);
        assert!(f_bs > 0.20 && f_bs < 0.35, "expected ~0.26, got {f_bs}");

        // Stationary battleship -> limited only by sig (420/450 = 0.933)
        let f_still = missile_damage_factor(420.0, 0.0, 450.0, 65.0, 0.944);
        assert!((f_still - 420.0 / 450.0).abs() < 1e-6);

        // Frigate (35m, 1500 m/s) -> tiny application
        let f_frig = missile_damage_factor(35.0, 1500.0, 450.0, 65.0, 0.944);
        assert!(f_frig < 0.01);
    }
}
