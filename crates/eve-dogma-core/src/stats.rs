//! Output `ShipStats` snapshot and cross-version comparison delta structures.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::fit::SlotType;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipStats {
    pub sde_build: u32,
    pub sde_label: String,
    pub ship_type_id: u32,
    pub ship_name: String,
    pub fitting: FittingResources,
    pub offense: OffenseStats,
    #[serde(default)]
    pub mining: MiningStats,
    pub defense: DefenseStats,
    pub capacitor: CapacitorStats,
    pub targeting: TargetingStats,
    pub navigation: NavigationStats,
    pub drones: DroneStats,
    /// Per-fitted-module computed stats (aligned 1:1 with `FitState.modules`).
    pub module_stats: Vec<ModuleComputedStats>,
    /// Non-fatal warnings (e.g., missing type_id when evaluating against an older SDE).
    pub warnings: Vec<FitWarning>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MiningStats {
    /// Effective mining yield from active mining modules (lasers, strip miners, ice/gas harvesters) in m³/s.
    pub miner_yield_m3s: f64,
    /// Effective mining yield from active mining/ice/gas drones in m³/s.
    pub drone_yield_m3s: f64,
    /// Total effective mining yield in m³/s (`miner_yield_m3s + drone_yield_m3s`).
    pub total_yield_m3s: f64,
    /// Asteroid/ice/cloud drain from active mining modules (yield + expected residue) in m³/s.
    pub miner_drain_m3s: f64,
    /// Asteroid/ice/cloud drain from active mining drones (yield + expected residue) in m³/s.
    pub drone_drain_m3s: f64,
    /// Combined drain (yield + expected residue) in m³/s.
    pub total_drain_m3s: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FittingResources {
    pub cpu_used: f64,
    pub cpu_output: f64,
    pub power_used: f64,
    pub power_output: f64,
    pub calibration_used: f64,
    pub calibration_output: f64,
    pub high_slots_used: u32,
    pub high_slots_total: u32,
    pub mid_slots_used: u32,
    pub mid_slots_total: u32,
    pub low_slots_used: u32,
    pub low_slots_total: u32,
    pub rig_slots_used: u32,
    pub rig_slots_total: u32,
    pub subsystem_slots_used: u32,
    pub subsystem_slots_total: u32,
    pub turret_hardpoints_used: u32,
    pub turret_hardpoints_total: u32,
    pub launcher_hardpoints_used: u32,
    pub launcher_hardpoints_total: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OffenseStats {
    pub total_dps: f64,
    pub turret_dps: f64,
    pub missile_dps: f64,
    pub drone_dps: f64,
    #[serde(default)]
    pub smartbomb_dps: f64,
    pub total_volley: f64,
    pub turret_volley: f64,
    pub missile_volley: f64,
    pub drone_volley: f64,
    #[serde(default)]
    pub smartbomb_volley: f64,
    pub em_dps: f64,
    pub thermal_dps: f64,
    pub kinetic_dps: f64,
    pub explosive_dps: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResistanceProfile {
    /// Resistances in `[0.0, 1.0]` (e.g., `0.75` = 75% resistance).
    pub em: f64,
    pub thermal: f64,
    pub kinetic: f64,
    pub explosive: f64,
}

impl ResistanceProfile {
    pub fn from_resonances(em: f64, thermal: f64, kinetic: f64, explosive: f64) -> Self {
        Self {
            em: (1.0 - em).clamp(0.0, 0.9999),
            thermal: (1.0 - thermal).clamp(0.0, 0.9999),
            kinetic: (1.0 - kinetic).clamp(0.0, 0.9999),
            explosive: (1.0 - explosive).clamp(0.0, 0.9999),
        }
    }

    pub fn effective_hp(&self, raw_hp: f64, profile: [f64; 4]) -> f64 {
        let taken = profile[0] * (1.0 - self.em)
            + profile[1] * (1.0 - self.thermal)
            + profile[2] * (1.0 - self.kinetic)
            + profile[3] * (1.0 - self.explosive);
        if taken <= 1e-6 {
            raw_hp * 1e6
        } else {
            raw_hp / taken
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LayerStats {
    pub hp: f64,
    pub ehp: f64,
    pub resists: ResistanceProfile,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DefenseStats {
    pub total_hp: f64,
    pub total_ehp: f64,
    pub shield: LayerStats,
    pub armor: LayerStats,
    pub hull: LayerStats,
    /// Peak passive shield recharge in HP/s (occurs at 25% shield).
    pub passive_shield_regen_hps: f64,
    /// Peak passive shield recharge in EHP/s against active damage profile.
    pub passive_shield_regen_ehps: f64,
    /// Active shield boost HP/s.
    pub shield_boost_hps: f64,
    /// Active shield boost EHP/s.
    pub shield_boost_ehps: f64,
    /// Active armor repair HP/s.
    pub armor_repair_hps: f64,
    /// Active armor repair EHP/s.
    pub armor_repair_ehps: f64,
    /// Active hull repair HP/s.
    pub hull_repair_hps: f64,
    /// Combined effective tank (passive shield + active reps) in EHP/s.
    pub total_tank_ehps: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CapacitorStats {
    pub capacity: f64,
    /// Full recharge time constant `tau` in seconds (`rechargeRate / 1000`).
    pub recharge_time_s: f64,
    /// Peak natural recharge rate in GJ/s (`2.5 * capacity / recharge_time_s`).
    pub peak_recharge_gjs: f64,
    /// Total capacitor drain per second from active modules in GJ/s.
    pub total_drain_gjs: f64,
    /// Net delta at peak recharge (`peak_recharge_gjs - total_drain_gjs`).
    pub peak_delta_gjs: f64,
    /// Whether the capacitor stabilizes indefinitely.
    pub stable: bool,
    /// Stable capacitor fraction in `[0.0, 1.0]` when `stable == true`.
    pub stable_fraction: f64,
    /// Seconds until capacitor runs dry when `stable == false`.
    pub time_to_empty_s: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TargetingStats {
    pub max_target_range_m: f64,
    pub max_locked_targets: u32,
    pub scan_resolution_mm: f64,
    pub sensor_strength: f64,
    pub sensor_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NavigationStats {
    pub max_velocity_ms: f64,
    pub agility: f64,
    pub align_time_s: f64,
    pub mass_kg: f64,
    pub signature_radius_m: f64,
    pub warp_speed_aus: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DroneStats {
    pub bandwidth_used: f64,
    pub bandwidth_total: f64,
    pub bay_used_m3: f64,
    pub bay_total_m3: f64,
    pub active_drones: u32,
    pub max_active_drones: u32,
    #[serde(default)]
    pub fighter_bay_used_m3: f64,
    #[serde(default)]
    pub fighter_bay_total_m3: f64,
    #[serde(default)]
    pub fighter_tubes_used: u32,
    #[serde(default)]
    pub fighter_tubes_total: u32,
    #[serde(default)]
    pub cargo_used_m3: f64,
    #[serde(default)]
    pub cargo_total_m3: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModuleComputedStats {
    pub module_index: usize,
    pub type_id: u32,
    pub available: bool,
    pub cpu: f64,
    pub power: f64,
    pub calibration: f64,
    pub cycle_time_s: f64,
    pub cap_need: f64,
    /// Net capacitor flow in GJ/s (negative = drain, positive = Cap Booster / Nosferatu injection).
    #[serde(default)]
    pub cap_rate_gjs: f64,
    #[serde(default)]
    pub reload_time_s: f64,
    /// Max charges loaded in the module (`floor(module.capacity / charge.volume)`).
    #[serde(default)]
    pub charge_count: u32,
    pub dps: f64,
    pub volley: f64,
    pub optimal_m: f64,
    pub falloff_m: f64,
    pub tracking: f64,
    /// Pyfa-style context-sensitive Misc column value (e.g. tracking, RAH resists, cap booster cycle, neut/s, dmg mod %).
    #[serde(default)]
    pub misc_info: String,
    #[serde(default)]
    pub misc_tooltip: String,
    /// Estimated time to burnout in seconds when overheating (or from adjacent rack heat splash).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heat_time_s: Option<f64>,
    /// Selected final modified attributes for inspection / tooltips.
    pub attributes: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FitWarning {
    MissingType {
        type_id: u32,
        slot: SlotType,
        index: usize,
        message: String,
    },
    MissingHull {
        type_id: u32,
        message: String,
    },
    ResourceExceeded {
        resource: String,
        used: f64,
        output: f64,
    },
}

/// Cross-version comparison deltas (`current - baseline`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsDelta {
    pub baseline_build: u32,
    pub baseline_label: String,
    pub current_build: u32,
    pub current_label: String,
    pub dps_delta: f64,
    pub volley_delta: f64,
    pub ehp_delta: f64,
    pub shield_ehp_delta: f64,
    pub armor_ehp_delta: f64,
    pub hull_ehp_delta: f64,
    pub cpu_used_delta: f64,
    pub cpu_output_delta: f64,
    pub power_used_delta: f64,
    pub power_output_delta: f64,
    pub cap_stable_fraction_delta: f64,
    pub max_velocity_delta: f64,
    pub align_time_delta: f64,
}

impl StatsDelta {
    pub fn compute(baseline: &ShipStats, current: &ShipStats) -> Self {
        Self {
            baseline_build: baseline.sde_build,
            baseline_label: baseline.sde_label.clone(),
            current_build: current.sde_build,
            current_label: current.sde_label.clone(),
            dps_delta: current.offense.total_dps - baseline.offense.total_dps,
            volley_delta: current.offense.total_volley - baseline.offense.total_volley,
            ehp_delta: current.defense.total_ehp - baseline.defense.total_ehp,
            shield_ehp_delta: current.defense.shield.ehp - baseline.defense.shield.ehp,
            armor_ehp_delta: current.defense.armor.ehp - baseline.defense.armor.ehp,
            hull_ehp_delta: current.defense.hull.ehp - baseline.defense.hull.ehp,
            cpu_used_delta: current.fitting.cpu_used - baseline.fitting.cpu_used,
            cpu_output_delta: current.fitting.cpu_output - baseline.fitting.cpu_output,
            power_used_delta: current.fitting.power_used - baseline.fitting.power_used,
            power_output_delta: current.fitting.power_output - baseline.fitting.power_output,
            cap_stable_fraction_delta: current.capacitor.stable_fraction
                - baseline.capacitor.stable_fraction,
            max_velocity_delta: current.navigation.max_velocity_ms
                - baseline.navigation.max_velocity_ms,
            align_time_delta: current.navigation.align_time_s - baseline.navigation.align_time_s,
        }
    }
}
