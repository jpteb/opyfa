//! Fit state representation passed into `DogmaEngine`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Fitting rack / slot category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SlotType {
    High,
    Mid,
    Low,
    Rig,
    Subsystem,
    Drone,
    Implant,
    Booster,
    Cargo,
}

/// Active state of a fitted module (matching EVE Online / Pyfa states).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ModuleState {
    Offline,
    Online,
    Active,
    Overheated,
}

impl Default for ModuleState {
    fn default() -> Self {
        Self::Active
    }
}

impl ModuleState {
    pub fn is_online_or_higher(self) -> bool {
        !matches!(self, Self::Offline)
    }

    pub fn is_active_or_higher(self) -> bool {
        matches!(self, Self::Active | Self::Overheated)
    }

    pub fn is_overheated(self) -> bool {
        matches!(self, Self::Overheated)
    }
}

/// A fitted module, rig, or subsystem in a ship slot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FittedModule {
    pub type_id: u32,
    pub slot: SlotType,
    #[serde(default)]
    pub state: ModuleState,
    #[serde(default)]
    pub charge_type_id: Option<u32>,
    /// Optional Abyssal mutaplasmid attribute overrides (`attribute_id -> mutated_value`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mutaplasmid_overrides: BTreeMap<u32, f64>,
    /// Optional Triglavian spool-up factor in `[0.0, 1.0]` (0.0 = base, 1.0 = max spool).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool_factor: Option<f64>,
    /// Optional manual Reactive Armor Hardener resistance split `[em, therm, kin, exp]`
    /// (each in `[0.0, 0.60]`, total pool `<= 0.60`). When `None` and `rah_auto_adapt == false`,
    /// uses EVE's unshifted base `[0.15, 0.15, 0.15, 0.15]`, independent of the Defense damage profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rah_resists: Option<[f64; 4]>,
    /// When `true`, iteratively adapts RAH resists to `FitState.damage_profile`.
    /// Defaults to `false` so RAH resists remain independent of the Defense damage profile.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rah_auto_adapt: bool,
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// A stack of drones in the drone bay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FittedDrone {
    pub type_id: u32,
    pub quantity: u32,
    /// Number of drones currently active/deployed in space.
    pub active_count: u32,
}

/// A squadron of fighters in the fighter bay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FittedFighter {
    pub type_id: u32,
    pub quantity: u32,
    /// Number of active fighters in the squadron (0 = recalled).
    pub active_count: u32,
}

/// A fitted implant or booster.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FittedAugmentation {
    pub type_id: u32,
    #[serde(default = "default_true")]
    pub active: bool,
}

/// Cargo item entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CargoItem {
    pub type_id: u32,
    pub quantity: u32,
}

/// An external projected module/effect or fleet command burst applied onto the ship.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectedEffect {
    pub type_id: u32,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charge_type_id: Option<u32>,
    #[serde(default = "default_one")]
    pub count: u32,
}

/// Reference to a saved fit in the library used as a Projected fit (e.g., Logi / EWAR ship)
/// or Command fit (e.g., Claymore / Damnation / Vulture with real hull, skill, and Mindlink bonuses).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectedFitRef {
    pub fit_id: String,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default = "default_one")]
    pub count: u32,
}

fn default_true() -> bool {
    true
}

fn default_one() -> u32 {
    1
}

/// Character skill levels used during simulation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillProfile {
    pub name: String,
    /// Fallback level (0..=5) applied to all EVE skills unless overridden.
    pub default_level: u8,
    /// Specific skill overrides (`skill_type_id -> level 0..=5`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<u32, u8>,
}

impl Default for SkillProfile {
    fn default() -> Self {
        Self::all_v()
    }
}

impl SkillProfile {
    pub fn all_v() -> Self {
        Self {
            name: "All V".to_string(),
            default_level: 5,
            overrides: BTreeMap::new(),
        }
    }

    pub fn all_iv() -> Self {
        Self {
            name: "All IV".to_string(),
            default_level: 4,
            overrides: BTreeMap::new(),
        }
    }

    pub fn all_zero() -> Self {
        Self {
            name: "All 0".to_string(),
            default_level: 0,
            overrides: BTreeMap::new(),
        }
    }

    pub fn level_for(&self, skill_type_id: u32) -> u8 {
        self.overrides
            .get(&skill_type_id)
            .copied()
            .unwrap_or(self.default_level)
            .min(5)
    }
}

/// Incoming damage profile used for EHP & Reactive Armor Hardener convergence.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DamageProfile {
    pub em: f64,
    pub thermal: f64,
    pub kinetic: f64,
    pub explosive: f64,
}

impl Default for DamageProfile {
    fn default() -> Self {
        Self::uniform()
    }
}

impl DamageProfile {
    pub fn uniform() -> Self {
        Self {
            em: 0.25,
            thermal: 0.25,
            kinetic: 0.25,
            explosive: 0.25,
        }
    }

    pub fn normalized(self) -> [f64; 4] {
        let sum = self.em.max(0.0)
            + self.thermal.max(0.0)
            + self.kinetic.max(0.0)
            + self.explosive.max(0.0);
        if sum <= f64::EPSILON {
            [0.25, 0.25, 0.25, 0.25]
        } else {
            [
                self.em.max(0.0) / sum,
                self.thermal.max(0.0) / sum,
                self.kinetic.max(0.0) / sum,
                self.explosive.max(0.0) / sum,
            ]
        }
    }
}

/// Complete ship fit state evaluated by `DogmaEngine`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FitState {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub ship_type_id: u32,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub modules: Vec<FittedModule>,
    #[serde(default)]
    pub drones: Vec<FittedDrone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fighters: Vec<FittedFighter>,
    #[serde(default)]
    pub implants: Vec<FittedAugmentation>,
    #[serde(default)]
    pub boosters: Vec<FittedAugmentation>,
    #[serde(default)]
    pub cargo: Vec<CargoItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projected: Vec<ProjectedEffect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projected_fits: Vec<ProjectedFitRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command_bursts: Vec<ProjectedEffect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command_fits: Vec<ProjectedFitRef>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default)]
    pub skills: SkillProfile,
    #[serde(default)]
    pub damage_profile: DamageProfile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sde_build: Option<u32>,
}

impl FitState {
    pub fn new(ship_type_id: u32, name: impl Into<String>) -> Self {
        Self {
            id: String::new(),
            name: name.into(),
            ship_type_id,
            folder: String::new(),
            tags: Vec::new(),
            modules: Vec::new(),
            drones: Vec::new(),
            fighters: Vec::new(),
            implants: Vec::new(),
            boosters: Vec::new(),
            cargo: Vec::new(),
            projected: Vec::new(),
            projected_fits: Vec::new(),
            command_bursts: Vec::new(),
            command_fits: Vec::new(),
            notes: String::new(),
            skills: SkillProfile::all_v(),
            damage_profile: DamageProfile::uniform(),
            sde_build: None,
        }
    }
}
