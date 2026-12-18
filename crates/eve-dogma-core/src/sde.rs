//! Compact SDE data structures and binary bundle serialization (`postcard` + `zstd`).
//!
//! Numeric calculation tables (`SdeNumericData`) are stored separately from optional
//! localization/UI string tables (`SdeStrings`) so the calculation engine operates strictly
//! on dense integer IDs and `f64` values.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use thiserror::Error;

use crate::constants::{attrs, categories, effects, groups};
use crate::fit::SlotType;

/// Format version embedded in every compiled binary SDE bundle.
pub const SDE_BUNDLE_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum SdeError {
    #[error("failed to decompress zstd SDE bundle: {0}")]
    Decompress(String),
    #[error("failed to deserialize postcard SDE bundle: {0}")]
    Deserialize(#[from] postcard::Error),
    #[error("unsupported SDE bundle format version {found} (expected {expected})")]
    UnsupportedVersion { found: u32, expected: u32 },
}

/// Top-level manifest (`sde-manifest.json`) listing available compiled SDE builds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdeManifest {
    pub latest_build: u32,
    pub builds: Vec<SdeManifestEntry>,
}

/// Metadata entry for one versioned SDE bundle in `sde-manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdeManifestEntry {
    pub build: u32,
    pub label: String,
    pub release_date: String,
    pub filename: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Complete compiled SDE bundle deserialized from `sde-<build>.bin.zst`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdeBundle {
    pub format_version: u32,
    pub build: u32,
    pub label: String,
    pub release_date: String,
    /// Core numeric tables required by the Dogma solver.
    pub numeric: SdeNumericData,
    /// Separate localization / UI string tables (optional for headless numeric runs).
    pub strings: SdeStrings,
}

/// Pure numeric tables for dense integer lookups inside the Dogma engine.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SdeNumericData {
    pub types: HashMap<u32, TypeRecord>,
    pub groups: HashMap<u32, GroupRecord>,
    pub categories: HashMap<u32, CategoryRecord>,
    pub market_groups: HashMap<u32, MarketGroupRecord>,
    pub dogma_attributes: HashMap<u32, DogmaAttributeRecord>,
    pub dogma_effects: HashMap<u32, DogmaEffectRecord>,
    pub type_dogma: HashMap<u32, TypeDogma>,
}

/// Optional localization/UI table kept separate from numeric engine data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SdeStrings {
    pub type_names: HashMap<u32, String>,
    pub group_names: HashMap<u32, String>,
    pub category_names: HashMap<u32, String>,
    pub market_group_names: HashMap<u32, String>,
    pub attribute_names: HashMap<u32, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeRecord {
    pub type_id: u32,
    pub group_id: u32,
    pub category_id: u32,
    pub market_group_id: Option<u32>,
    pub mass: f64,
    pub volume: f64,
    pub capacity: f64,
    pub radius: f64,
    pub meta_group_id: Option<u32>,
    /// Parent base type ID for meta/T2/faction variants (used for meta-variant swapping).
    pub variation_parent_type_id: Option<u32>,
    pub published: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupRecord {
    pub group_id: u32,
    pub category_id: u32,
    pub published: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryRecord {
    pub category_id: u32,
    pub published: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketGroupRecord {
    pub market_group_id: u32,
    pub parent_group_id: Option<u32>,
    pub has_types: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DogmaAttributeRecord {
    pub attribute_id: u32,
    pub default_value: f64,
    pub high_is_good: bool,
    pub stackable: bool,
    pub unit_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DogmaEffectRecord {
    pub effect_id: u32,
    /// CCP effectCategory: 0=Passive, 1=Active, 2=Target, 3=Area, 4=Online, 5=Overload, 7=System
    pub effect_category: u32,
    pub is_assistance: bool,
    pub is_offensive: bool,
    pub discharge_attribute_id: Option<u32>,
    pub duration_attribute_id: Option<u32>,
    pub range_attribute_id: Option<u32>,
    pub falloff_attribute_id: Option<u32>,
    pub tracking_speed_attribute_id: Option<u32>,
    pub modifiers: Vec<ModifierInfo>,
}

/// Target domain of a Dogma modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModifierDomain {
    /// The item itself (`itemID`).
    Item,
    /// The ship hull (`shipID`).
    Ship,
    /// The character (`charID`).
    Char,
    /// The module/charge paired with this item (`otherID`).
    Other,
    /// Projected target (`targetID`).
    Target,
    /// Upwell structure (`structureID`).
    Structure,
}

/// Filter function of a Dogma modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModifierFunc {
    /// Directly modifies `modified_attribute_id` on the target domain item.
    ItemModifier,
    /// Modifies all items fitted to `domain` (typically `Ship`).
    LocationModifier,
    /// Modifies all items fitted to `domain` matching `group_id`.
    LocationGroupModifier,
    /// Modifies all items fitted to `domain` requiring `skill_type_id`.
    LocationRequiredSkillModifier,
    /// Modifies all items owned by `domain` (typically `Char`, e.g., drones/missiles/ship) requiring `skill_type_id`.
    OwnerRequiredSkillModifier,
}

/// Strict EVE Dogma modifier operation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ModifierOp {
    /// -1: Pre-assignment
    PreAssign = 0,
    /// 0: Pre-multiply
    PreMul = 1,
    /// 1: Pre-divide
    PreDiv = 2,
    /// 2: Addition
    ModAdd = 3,
    /// 3: Subtraction
    ModSub = 4,
    /// 4: Post-multiply (stacking-penalized if non-stackable)
    PostMul = 5,
    /// 5: Post-divide (stacking-penalized if non-stackable)
    PostDiv = 6,
    /// 6: Post-percent `val * (1 + mod/100)` (stacking-penalized if non-stackable)
    PostPercent = 7,
    /// 7: Post-assignment
    PostAssign = 8,
}

impl ModifierOp {
    /// Convert CCP SDE integer operation code to `ModifierOp`.
    pub fn from_ccp_code(code: i32) -> Option<Self> {
        match code {
            -1 => Some(Self::PreAssign),
            0 => Some(Self::PreMul),
            1 => Some(Self::PreDiv),
            2 => Some(Self::ModAdd),
            3 => Some(Self::ModSub),
            4 => Some(Self::PostMul),
            5 => Some(Self::PostDiv),
            6 => Some(Self::PostPercent),
            7 => Some(Self::PostAssign),
            _ => None,
        }
    }

    pub fn is_stacking_candidate(self) -> bool {
        matches!(self, Self::PostMul | Self::PostDiv | Self::PostPercent)
    }
}

/// Modifier specification extracted from CCP `dogmaEffects.modifierInfo`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModifierInfo {
    pub domain: ModifierDomain,
    pub func: ModifierFunc,
    pub modified_attribute_id: u32,
    pub modifying_attribute_id: u32,
    pub operation: ModifierOp,
    pub group_id: Option<u32>,
    pub skill_type_id: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TypeDogma {
    pub attributes: Vec<(u32, f64)>,
    pub effects: Vec<(u32, bool)>,
}

impl SdeBundle {
    /// Deserialize a bundle from raw `postcard` bytes.
    pub fn from_postcard_bytes(bytes: &[u8]) -> Result<Self, SdeError> {
        let bundle: SdeBundle = postcard::from_bytes(bytes)?;
        if bundle.format_version != SDE_BUNDLE_FORMAT_VERSION {
            return Err(SdeError::UnsupportedVersion {
                found: bundle.format_version,
                expected: SDE_BUNDLE_FORMAT_VERSION,
            });
        }
        Ok(bundle)
    }

    /// Serialize this bundle to raw `postcard` bytes.
    pub fn to_postcard_bytes(&self) -> Result<Vec<u8>, SdeError> {
        Ok(postcard::to_allocvec(self)?)
    }

    /// Decompress a `.bin.zst` bundle using pure-Rust `ruzstd` (WASM-compatible) and deserialize.
    pub fn from_zstd_bytes(bytes: &[u8]) -> Result<Self, SdeError> {
        let mut decoder = ruzstd::decoding::StreamingDecoder::new(bytes)
            .map_err(|e| SdeError::Decompress(e.to_string()))?;
        let mut raw = Vec::new();
        decoder
            .read_to_end(&mut raw)
            .map_err(|e| SdeError::Decompress(e.to_string()))?;
        Self::from_postcard_bytes(&raw)
    }

    /// Serialize this bundle to gzip-compressed `postcard` bytes (pure-Rust, WASM-compatible).
    pub fn to_gzip_bytes(&self) -> Result<Vec<u8>, SdeError> {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let raw = self.to_postcard_bytes()?;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(&raw)
            .map_err(|e| SdeError::Decompress(e.to_string()))?;
        encoder
            .finish()
            .map_err(|e| SdeError::Decompress(e.to_string()))
    }

    /// Decompress a gzip-compressed `postcard` bundle and deserialize.
    pub fn from_gzip_bytes(bytes: &[u8]) -> Result<Self, SdeError> {
        use flate2::read::GzDecoder;

        let mut decoder = GzDecoder::new(bytes);
        let mut raw = Vec::new();
        decoder
            .read_to_end(&mut raw)
            .map_err(|e| SdeError::Decompress(e.to_string()))?;
        Self::from_postcard_bytes(&raw)
    }

    /// Auto-detect Zstd (`.bin.zst`), Gzip (`.bin.gz`), or raw `postcard` bundle bytes.
    pub fn from_bytes_auto(bytes: &[u8]) -> Result<Self, SdeError> {
        if bytes.len() >= 4 && bytes[0..4] == [0x28, 0xB5, 0x2F, 0xFD] {
            Self::from_zstd_bytes(bytes)
        } else if bytes.len() >= 2 && bytes[0..2] == [0x1F, 0x8B] {
            Self::from_gzip_bytes(bytes)
        } else {
            Self::from_postcard_bytes(bytes)
        }
    }

    /// Resolve a type name by ID, falling back to `"Type #<id>"`.
    pub fn type_name(&self, type_id: u32) -> String {
        self.strings
            .type_names
            .get(&type_id)
            .cloned()
            .unwrap_or_else(|| format!("Type #{type_id}"))
    }

    /// Look up a base dogma attribute value on a type (falling back to the attribute default).
    pub fn base_attr(&self, type_id: u32, attr_id: u32) -> Option<f64> {
        if let Some(td) = self.numeric.type_dogma.get(&type_id) {
            for &(aid, val) in &td.attributes {
                if aid == attr_id {
                    return Some(val);
                }
            }
        }
        // Physical properties mirrored onto attributes in EVE
        if let Some(t) = self.numeric.types.get(&type_id) {
            match attr_id {
                attrs::MASS => return Some(t.mass),
                attrs::CAPACITY => return Some(t.capacity),
                _ => {}
            }
        }
        self.numeric
            .dogma_attributes
            .get(&attr_id)
            .map(|a| a.default_value)
    }

    /// Determine which fitting slot a module/rig/subsystem/drone/implant/booster belongs to.
    pub fn slot_for_type(&self, type_id: u32) -> Option<SlotType> {
        let rec = self.numeric.types.get(&type_id)?;
        if rec.category_id == categories::DRONE || rec.category_id == categories::FIGHTER {
            return Some(SlotType::Drone);
        }
        if rec.category_id == categories::IMPLANT {
            return if rec.group_id == groups::BOOSTER {
                Some(SlotType::Booster)
            } else {
                Some(SlotType::Implant)
            };
        }
        if rec.category_id == categories::SUBSYSTEM {
            return Some(SlotType::Subsystem);
        }
        if let Some(td) = self.numeric.type_dogma.get(&type_id) {
            for &(eid, _) in &td.effects {
                match eid {
                    effects::HI_POWER => return Some(SlotType::High),
                    effects::MED_POWER => return Some(SlotType::Mid),
                    effects::LO_POWER => return Some(SlotType::Low),
                    effects::RIG_SLOT => return Some(SlotType::Rig),
                    effects::SUBSYSTEM => return Some(SlotType::Subsystem),
                    _ => {}
                }
            }
        }
        None
    }

    /// Check if a type has a given effect ID.
    pub fn has_effect(&self, type_id: u32, effect_id: u32) -> bool {
        self.numeric
            .type_dogma
            .get(&type_id)
            .map(|td| td.effects.iter().any(|&(eid, _)| eid == effect_id))
            .unwrap_or(false)
    }

    /// Check if a type is an active module (has an active/target effect other than `online` #16).
    pub fn is_active_module(&self, type_id: u32) -> bool {
        let Some(td) = self.numeric.type_dogma.get(&type_id) else {
            return false;
        };
        td.effects.iter().any(|&(eid, _)| {
            if eid == effects::ONLINE {
                return false;
            }
            self.numeric
                .dogma_effects
                .get(&eid)
                .map(|e| {
                    e.effect_category == effects::CAT_ACTIVE
                        || e.effect_category == effects::CAT_TARGET
                })
                .unwrap_or(false)
        })
    }

    /// Check if a type can be overheated (has an overload effect).
    pub fn is_overheatable(&self, type_id: u32) -> bool {
        let Some(td) = self.numeric.type_dogma.get(&type_id) else {
            return false;
        };
        td.effects.iter().any(|&(eid, _)| {
            self.numeric
                .dogma_effects
                .get(&eid)
                .map(|e| e.effect_category == effects::CAT_OVERLOAD)
                .unwrap_or(false)
        })
    }

    /// Check if a type is a Cloaking Device (group 330).
    pub fn is_cloaking_device(&self, type_id: u32) -> bool {
        self.numeric
            .types
            .get(&type_id)
            .map(|t| t.group_id == groups::CLOAKING_DEVICE)
            .unwrap_or(false)
    }

    /// Maximum number of modules in this type's group that may be active simultaneously.
    ///
    /// - Propulsion Modules (group 46: Afterburners & Microwarpdrives) and Cloaking Devices
    ///   (group 330) are always limited to 1 active at a time.
    /// - Command Bursts (group 1770) have hull/rig-modified limits (Command Ships / Command
    ///   Processors allow 2-3+ active), so their base attribute of 1 is not hard-clamped here.
    /// - Other modules use CCP's `maxGroupActive` (attribute 763) when strictly positive.
    pub fn max_group_active(&self, type_id: u32) -> Option<u32> {
        let rec = self.numeric.types.get(&type_id)?;
        if rec.group_id == groups::PROPULSION_MODULE || rec.group_id == groups::CLOAKING_DEVICE {
            return Some(1);
        }
        if rec.group_id == groups::COMMAND_BURST {
            return None;
        }
        self.base_attr(type_id, attrs::MAX_GROUP_ACTIVE)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32)
    }

    /// Build a case-insensitive type name -> type_id lookup table.
    pub fn build_name_index(&self) -> HashMap<String, u32> {
        let mut map = HashMap::with_capacity(self.strings.type_names.len());
        for (&tid, name) in &self.strings.type_names {
            map.insert(name.to_lowercase(), tid);
        }
        map
    }

    /// Human-readable short label for EVE `metaGroupID`.
    pub fn meta_group_label(meta_group_id: Option<u32>) -> &'static str {
        match meta_group_id {
            Some(1) => "T1",
            Some(2) => "T2",
            Some(3) => "Storyline",
            Some(4) => "Faction",
            Some(5) => "Officer",
            Some(6) => "Deadspace",
            Some(14) => "T3",
            Some(52) => "Faction",
            Some(53) => "T2",
            Some(54) => "Abyssal",
            _ => "T1",
        }
    }

    /// Sort rank for EVE `metaGroupID` matching Pyfa's variation ordering.
    pub fn meta_group_sort_rank(meta_group_id: Option<u32>) -> u8 {
        match meta_group_id {
            Some(1) | None => 0,  // Tech I & Meta 1-4
            Some(2) | Some(53) => 1, // Tech II
            Some(14) => 2,        // Tech III
            Some(3) => 3,         // Storyline
            Some(4) | Some(52) => 4, // Faction
            Some(6) => 5,         // Deadspace
            Some(5) => 6,         // Officer
            Some(54) => 7,        // Abyssal
            _ => 8,
        }
    }

    /// Find meta variants sharing the same `variation_parent_type_id` (or self as parent),
    /// ordered like Pyfa (T1 -> Meta -> T2 -> Storyline -> Faction -> Deadspace -> Officer).
    /// For T3 Subsystems, returns all published subsystems for the same ship & subsystem slot.
    pub fn meta_variants(&self, type_id: u32) -> Vec<u32> {
        let Some(rec) = self.numeric.types.get(&type_id) else {
            return Vec::new();
        };
        if rec.category_id == categories::SUBSYSTEM {
            let hull = self.base_attr(type_id, attrs::FITS_TO_SHIP_TYPE);
            let sub_slot = self.base_attr(type_id, attrs::SUBSYSTEM_SLOT);
            if let (Some(h), Some(s)) = (hull, sub_slot) {
                let mut subs: Vec<(String, u32)> = self
                    .numeric
                    .types
                    .values()
                    .filter(|t| {
                        t.published
                            && t.category_id == categories::SUBSYSTEM
                            && self
                                .base_attr(t.type_id, attrs::FITS_TO_SHIP_TYPE)
                                .map(|v| (v - h).abs() < 0.01)
                                .unwrap_or(false)
                            && self
                                .base_attr(t.type_id, attrs::SUBSYSTEM_SLOT)
                                .map(|v| (v - s).abs() < 0.01)
                                .unwrap_or(false)
                    })
                    .map(|t| (self.type_name(t.type_id), t.type_id))
                    .collect();
                subs.sort_by(|a, b| a.0.cmp(&b.0));
                return subs.into_iter().map(|(_, tid)| tid).collect();
            }
        }
        if rec.category_id == categories::IMPLANT {
            let name = self.type_name(type_id);
            let my_slot = self.base_attr(type_id, attrs::IMPLANTNESS);

            // 1. Pirate/grade implant sets: "Low-grade / Mid-grade / High-grade <Family> <Piece>"
            let grade_suffix = name
                .strip_prefix("Low-grade ")
                .or_else(|| name.strip_prefix("Mid-grade "))
                .or_else(|| name.strip_prefix("High-grade "));
            if let Some(suffix) = grade_suffix {
                let grade_rank = |n: &str| -> u8 {
                    if n.starts_with("Low-grade ") {
                        0
                    } else if n.starts_with("Mid-grade ") {
                        1
                    } else if n.starts_with("High-grade ") {
                        2
                    } else {
                        3
                    }
                };
                let mut matches: Vec<(u8, String, u32)> = self
                    .numeric
                    .types
                    .values()
                    .filter(|t| t.published && t.category_id == categories::IMPLANT)
                    .filter_map(|t| {
                        let tn = self.type_name(t.type_id);
                        let ts = tn
                            .strip_prefix("Low-grade ")
                            .or_else(|| tn.strip_prefix("Mid-grade "))
                            .or_else(|| tn.strip_prefix("High-grade "))?;
                        if ts == suffix {
                            Some((grade_rank(&tn), tn, t.type_id))
                        } else {
                            None
                        }
                    })
                    .collect();
                if matches.len() > 1 {
                    matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                    return matches.into_iter().map(|(_, _, tid)| tid).collect();
                }
            }

            // 2. Hardwiring implants ending in code like "SM-703", "SS-905", "HG-1003"
            if let Some((prefix, code)) = name.rsplit_once(' ') {
                if let Some((letters, digits)) = code.split_once('-') {
                    if !letters.is_empty()
                        && letters.chars().all(|c| c.is_ascii_uppercase())
                        && digits.len() >= 3
                        && digits.chars().all(|c| c.is_ascii_digit())
                    {
                        let series_prefix = format!("{prefix} {letters}-");
                        let mut matches: Vec<(u32, String, u32)> = self
                            .numeric
                            .types
                            .values()
                            .filter(|t| {
                                t.published
                                    && t.category_id == categories::IMPLANT
                                    && self.base_attr(t.type_id, attrs::IMPLANTNESS) == my_slot
                            })
                            .filter_map(|t| {
                                let tn = self.type_name(t.type_id);
                                let rest = tn.strip_prefix(&series_prefix)?;
                                let num: u32 = rest.parse().ok()?;
                                Some((num, tn, t.type_id))
                            })
                            .collect();
                        if matches.len() > 1 {
                            matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                            return matches.into_iter().map(|(_, _, tid)| tid).collect();
                        }
                    }
                }
            }

            // 3. Attribute Enhancers (Slots 1-5)
            const ENHANCER_STEMS: &[&str] = &[
                "Ocular Filter",
                "Memory Augmentation",
                "Neural Boost",
                "Cybernetic Subprocessor",
                "Social Adaptation Chip",
            ];
            if let Some(&stem) = ENHANCER_STEMS.iter().find(|&&s| name.contains(s)) {
                let mut matches: Vec<(f64, String, u32)> = self
                    .numeric
                    .types
                    .values()
                    .filter(|t| {
                        t.published
                            && t.category_id == categories::IMPLANT
                            && self.base_attr(t.type_id, attrs::IMPLANTNESS) == my_slot
                    })
                    .filter_map(|t| {
                        let tn = self.type_name(t.type_id);
                        if tn.contains(stem) {
                            let meta = self.base_attr(t.type_id, attrs::META_LEVEL).unwrap_or(0.0);
                            Some((meta, tn, t.type_id))
                        } else {
                            None
                        }
                    })
                    .collect();
                if matches.len() > 1 {
                    matches.sort_by(|a, b| {
                        a.0.partial_cmp(&b.0)
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| a.1.cmp(&b.1))
                    });
                    return matches.into_iter().map(|(_, _, tid)| tid).collect();
                }
            }
        }

        let parent = rec.variation_parent_type_id.unwrap_or(type_id);
        let mut variants: Vec<(u8, f64, String, u32)> = self
            .numeric
            .types
            .values()
            .filter(|t| {
                t.published
                    && (t.type_id == parent || t.variation_parent_type_id == Some(parent))
            })
            .map(|t| {
                let rank = Self::meta_group_sort_rank(t.meta_group_id);
                let meta = self.base_attr(t.type_id, attrs::META_LEVEL).unwrap_or(0.0);
                (rank, meta, self.type_name(t.type_id), t.type_id)
            })
            .collect();
        variants.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.2.cmp(&b.2))
        });
        variants.into_iter().map(|(_, _, _, tid)| tid).collect()
    }

    /// List compatible charge `type_id`s for a given module `type_id`.
    pub fn compatible_charges(&self, module_type_id: u32) -> Vec<u32> {
        let mut allowed_groups = Vec::new();
        for attr in [
            attrs::CHARGE_GROUP_1,
            attrs::CHARGE_GROUP_2,
            attrs::CHARGE_GROUP_3,
            attrs::CHARGE_GROUP_4,
            attrs::CHARGE_GROUP_5,
        ] {
            if let Some(g) = self.base_attr(module_type_id, attr) {
                if g > 0.0 {
                    allowed_groups.push(g as u32);
                }
            }
        }
        if allowed_groups.is_empty() {
            return Vec::new();
        }
        let req_size = self.base_attr(module_type_id, attrs::CHARGE_SIZE);
        let mod_capacity = self
            .numeric
            .types
            .get(&module_type_id)
            .map(|t| t.capacity)
            .unwrap_or(0.0);
        let mut charges: Vec<u32> = self
            .numeric
            .types
            .values()
            .filter(|t| {
                t.published
                    && t.category_id == categories::CHARGE
                    && allowed_groups.contains(&t.group_id)
                    && (mod_capacity <= 0.0 || t.volume <= 0.0 || t.volume <= mod_capacity + 1e-6)
                    && match req_size {
                        Some(sz) if sz > 0.0 => self
                            .base_attr(t.type_id, attrs::CHARGE_SIZE)
                            .map(|cs| (cs - sz).abs() < 0.01)
                            .unwrap_or(true),
                        _ => true,
                    }
            })
            .map(|t| t.type_id)
            .collect();
        charges.sort_by(|a, b| self.type_name(*a).cmp(&self.type_name(*b)));
        charges
    }
}
