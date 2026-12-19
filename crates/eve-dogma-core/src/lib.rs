//! Pure Rust EVE Online Dogma simulation engine (`eve-dogma-core`).
//!
//! Designed for sub-millisecond recalculation both natively and compiled to WebAssembly.

pub mod cap_sim;
pub mod constants;
pub mod engine;
pub mod fit;
pub mod fuzzwork;
pub mod graph;
pub mod heat_sim;
pub mod sde;
pub mod stats;

pub use engine::DogmaEngine;
pub use fit::{
    CargoItem, DamageProfile, FitState, FittedAugmentation, FittedDrone, FittedFighter,
    FittedModule, ModuleState, ProjectedEffect, ProjectedFitRef, SkillProfile, SlotType,
};
pub use sde::{
    CategoryRecord, DogmaAttributeRecord, DogmaEffectRecord, GroupRecord, MarketGroupRecord,
    ModifierDomain, ModifierFunc, ModifierInfo, ModifierOp, SdeBundle, SdeError, SdeManifest,
    SdeManifestEntry, SdeNumericData, SdeStrings, TypeDogma, TypeRecord, SDE_BUNDLE_FORMAT_VERSION,
};
pub use stats::{
    CapacitorStats, DefenseStats, DroneStats, FitWarning, FittingResources, LayerStats,
    MiningStats, ModuleComputedStats, NavigationStats, OffenseStats, ResistanceProfile, ShipStats,
    StatsDelta, TargetingStats,
};
