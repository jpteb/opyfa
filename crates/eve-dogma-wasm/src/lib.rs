//! Thin `wasm-bindgen` wrapper exposing `eve-dogma-core` and `eve-fit-formats` to the browser.

use eve_dogma_core::{
    constants::{attrs, categories, effects},
    graph::{evaluate_graph_series, GraphRequest, GraphSeries},
    DogmaEngine, FitState, SdeBundle, SlotType, StatsDelta,
};
use eve_fit_formats::{
    decode_share_hash, encode_share_hash, export_dna, export_eft, export_library_zip,
    import_library_zip, parse_dna, parse_eft, parse_xml, FitLibrary,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use wasm_bindgen::prelude::*;

mod variant_diff;

#[derive(Serialize)]
struct SdeMetadataJs {
    build: u32,
    label: String,
    release_date: String,
    type_count: usize,
    ship_count: usize,
    market_group_count: usize,
}

#[derive(Serialize)]
struct MarketGroupNodeJs {
    id: u32,
    parent_id: Option<u32>,
    name: String,
    has_types: bool,
    direct_item_count: usize,
    total_item_count: usize,
}

#[derive(Serialize)]
struct ItemSummaryJs {
    type_id: u32,
    name: String,
    group_id: u32,
    group_name: String,
    category_id: u32,
    market_group_id: Option<u32>,
    slot: Option<SlotType>,
    meta_level: f64,
    meta_group_id: Option<u32>,
    meta_group_name: &'static str,
    variation_count: usize,
    is_active: bool,
    is_overheatable: bool,
    uses_turret_hardpoint: bool,
    uses_launcher_hardpoint: bool,
    rig_size: Option<u32>,
    max_group_fitted: Option<u32>,
    max_group_active: Option<u32>,
    is_cloak: bool,
    fits_to_ship_type: Option<u32>,
    subsystem_slot: Option<u32>,
    volume: f64,
    drone_bandwidth: f64,
    implant_slot: Option<u32>,
    booster_slot: Option<u32>,
    is_fighter: bool,
    cpu: f64,
    power: f64,
    calibration: f64,
}

#[derive(Serialize)]
struct ChargeGroupJs {
    label: String,
    sub_top_label: Option<&'static str>,
    sub_bottom_label: Option<&'static str>,
    variants: Vec<ItemSummaryJs>,
}

#[derive(Serialize)]
struct GroupedChargesJs {
    top_label: Option<&'static str>,
    bottom_label: Option<&'static str>,
    groups: Vec<ChargeGroupJs>,
}

#[derive(Serialize)]
struct EftParseResponseJs {
    fit: FitState,
    warnings: Vec<String>,
}

/// WebAssembly handle owning an immutable deserialized SDE bundle and calculation engine.
/// Multiple instances can be created simultaneously for cross-version SDE comparison.
#[wasm_bindgen]
pub struct WasmDogmaEngine {
    engine: DogmaEngine,
    /// Precomputed `variation_parent_id -> count of published variants` for O(1) lookup.
    variation_counts: HashMap<u32, usize>,
    /// Precomputed `market_group_id -> sorted list of published item type_ids`.
    market_group_items: HashMap<u32, Vec<u32>>,
}

#[wasm_bindgen]
impl WasmDogmaEngine {
    /// Decompress a `.bin.zst` (Zstd), `.bin.gz` (Gzip), or raw postcard SDE bundle
    /// and instantiate a `WasmDogmaEngine`.
    #[wasm_bindgen(constructor)]
    pub fn from_zstd_bytes(bytes: &[u8]) -> Result<WasmDogmaEngine, JsValue> {
        let sde = SdeBundle::from_bytes_auto(bytes)
            .map_err(|e| JsValue::from_str(&format!("SDE load error: {e}")))?;

        let mut variation_counts: HashMap<u32, usize> = HashMap::new();
        let mut market_group_items: HashMap<u32, Vec<u32>> = HashMap::new();

        for t in sde.numeric.types.values() {
            if !t.published {
                continue;
            }
            let parent = t.variation_parent_type_id.unwrap_or(t.type_id);
            *variation_counts.entry(parent).or_default() += 1;

            if t.category_id != categories::SKILL {
                if let Some(mg) = t.market_group_id {
                    market_group_items.entry(mg).or_default().push(t.type_id);
                }
            }
        }

        // Sort each market group's items in Pyfa order: meta group rank -> meta level -> name
        for items in market_group_items.values_mut() {
            items.sort_by(|&a, &b| {
                let ta = &sde.numeric.types[&a];
                let tb = &sde.numeric.types[&b];
                let ra = SdeBundle::meta_group_sort_rank(ta.meta_group_id);
                let rb = SdeBundle::meta_group_sort_rank(tb.meta_group_id);
                let ma = sde.base_attr(a, attrs::META_LEVEL).unwrap_or(0.0);
                let mb = sde.base_attr(b, attrs::META_LEVEL).unwrap_or(0.0);
                ra.cmp(&rb)
                    .then_with(|| ma.partial_cmp(&mb).unwrap_or(std::cmp::Ordering::Equal))
                    .then_with(|| sde.type_name(a).cmp(&sde.type_name(b)))
            });
        }

        Ok(Self {
            engine: DogmaEngine::new(sde),
            variation_counts,
            market_group_items,
        })
    }

    /// Return metadata for the loaded SDE bundle.
    pub fn metadata(&self) -> Result<JsValue, JsValue> {
        let sde = self.engine.sde();
        let ship_count = sde
            .numeric
            .types
            .values()
            .filter(|t| t.published && t.category_id == categories::SHIP)
            .count();
        to_js(&SdeMetadataJs {
            build: sde.build,
            label: sde.label.clone(),
            release_date: sde.release_date.clone(),
            type_count: sde.numeric.types.len(),
            ship_count,
            market_group_count: sde.numeric.market_groups.len(),
        })
    }

    /// Return the EVE in-game Market Group hierarchy (for both Market Browser and Ship Tree).
    pub fn get_market_tree(&self) -> Result<JsValue, JsValue> {
        let sde = self.engine.sde();

        // Compute recursive total item counts per market group
        let mut total_counts: HashMap<u32, usize> = HashMap::new();
        for (&mg_id, items) in &self.market_group_items {
            let count = items.len();
            let mut cur = Some(mg_id);
            while let Some(id) = cur {
                *total_counts.entry(id).or_default() += count;
                cur = sde
                    .numeric
                    .market_groups
                    .get(&id)
                    .and_then(|mg| mg.parent_group_id);
            }
        }

        let mut nodes: Vec<MarketGroupNodeJs> = sde
            .numeric
            .market_groups
            .values()
            .filter_map(|mg| {
                let total = total_counts.get(&mg.market_group_id).copied().unwrap_or(0);
                if total == 0 {
                    return None;
                }
                let direct = self
                    .market_group_items
                    .get(&mg.market_group_id)
                    .map(|v| v.len())
                    .unwrap_or(0);
                let name = sde
                    .strings
                    .market_group_names
                    .get(&mg.market_group_id)
                    .cloned()
                    .unwrap_or_else(|| format!("Group #{}", mg.market_group_id));
                Some(MarketGroupNodeJs {
                    id: mg.market_group_id,
                    parent_id: mg.parent_group_id,
                    name,
                    has_types: mg.has_types || direct > 0,
                    direct_item_count: direct,
                    total_item_count: total,
                })
            })
            .collect();

        nodes.sort_by(|a, b| a.name.cmp(&b.name));
        to_js(&nodes)
    }

    /// List all published items directly in a given EVE `market_group_id` (sorted like Pyfa).
    pub fn list_items_in_market_group(&self, market_group_id: u32) -> Result<JsValue, JsValue> {
        let items: Vec<ItemSummaryJs> = self
            .market_group_items
            .get(&market_group_id)
            .map(|ids| ids.iter().map(|&tid| self.summarize_type(tid)).collect())
            .unwrap_or_default();
        to_js(&items)
    }

    /// List all published ships sorted by group and name.
    pub fn list_ships(&self) -> Result<JsValue, JsValue> {
        let sde = self.engine.sde();
        let mut ships: Vec<ItemSummaryJs> = sde
            .numeric
            .types
            .values()
            .filter(|t| t.published && t.category_id == categories::SHIP)
            .map(|t| self.summarize_type(t.type_id))
            .collect();
        ships.sort_by(|a, b| a.group_name.cmp(&b.group_name).then_with(|| a.name.cmp(&b.name)));
        to_js(&ships)
    }

    /// Search fitting items by substring query and optional slot filter (`"High"`, `"Mid"`, `"Low"`,
    /// `"Rig"`, `"Subsystem"`, `"Drone"`, `"Implant"`, `"Booster"`, `"Charge"`).
    pub fn search_items(
        &self,
        query: &str,
        slot_filter: Option<String>,
        limit: Option<usize>,
    ) -> Result<JsValue, JsValue> {
        let sde = self.engine.sde();
        let q = query.trim().to_lowercase();
        let tokens: Vec<&str> = q.split_whitespace().collect();
        let max_results = limit.unwrap_or(200);

        let mut scored: Vec<(u8, u8, f64, ItemSummaryJs)> = sde
            .numeric
            .types
            .values()
            .filter(|t| {
                t.published
                    && t.category_id != categories::SHIP
                    && t.category_id != categories::SKILL
            })
            .filter_map(|t| {
                if let Some(ref sf) = slot_filter {
                    if sf == "Charge" {
                        if t.category_id != categories::CHARGE {
                            return None;
                        }
                    } else {
                        let slot = sde.slot_for_type(t.type_id);
                        let matches = match sf.as_str() {
                            "High" => slot == Some(SlotType::High),
                            "Mid" => slot == Some(SlotType::Mid),
                            "Low" => slot == Some(SlotType::Low),
                            "Rig" => slot == Some(SlotType::Rig),
                            "Subsystem" => slot == Some(SlotType::Subsystem),
                            "Drone" => slot == Some(SlotType::Drone),
                            "Implant" => slot == Some(SlotType::Implant),
                            "Booster" => slot == Some(SlotType::Booster),
                            _ => true,
                        };
                        if !matches {
                            return None;
                        }
                    }
                }

                let name = sde.type_name(t.type_id);
                let name_lower = name.to_lowercase();
                let mut match_tier = 2u8;
                if !tokens.is_empty() {
                    let group = sde
                        .strings
                        .group_names
                        .get(&t.group_id)
                        .map(|g| g.to_lowercase())
                        .unwrap_or_default();
                    let mg = t
                        .market_group_id
                        .and_then(|id| sde.strings.market_group_names.get(&id))
                        .map(|m| m.to_lowercase())
                        .unwrap_or_default();
                    if !tokens
                        .iter()
                        .all(|tok| name_lower.contains(tok) || group.contains(tok) || mg.contains(tok))
                    {
                        return None;
                    }
                    if name_lower.starts_with(&q) {
                        match_tier = 0;
                    } else if name_lower.contains(&q) {
                        match_tier = 1;
                    }
                }

                let summary = self.summarize_type(t.type_id);
                let rank = SdeBundle::meta_group_sort_rank(t.meta_group_id);
                Some((match_tier, rank, summary.meta_level, summary))
            })
            .collect();

        scored.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.3.name.cmp(&b.3.name))
        });
        scored.truncate(max_results);
        let results: Vec<ItemSummaryJs> = scored.into_iter().map(|(_, _, _, s)| s).collect();
        to_js(&results)
    }

    /// Return item summary for a single `type_id` (or `null` if missing from this SDE).
    pub fn get_item(&self, type_id: u32) -> Result<JsValue, JsValue> {
        if !self.engine.sde().numeric.types.contains_key(&type_id) {
            return Ok(JsValue::NULL);
        }
        to_js(&self.summarize_type(type_id))
    }

    /// Return raw SDE base attributes (`{ [attr_id]: value }`) for Abyssal mutaplasmid rolling.
    pub fn get_base_attributes(&self, type_id: u32) -> Result<JsValue, JsValue> {
        let mut map = BTreeMap::new();
        if let Some(td) = self.engine.sde().numeric.type_dogma.get(&type_id) {
            for &(aid, val) in &td.attributes {
                map.insert(aid, val);
            }
        }
        to_js(&map)
    }

    /// Return meta variants for a module, drone, subsystem, or implant `type_id`.
    pub fn get_meta_variants(&self, type_id: u32) -> Result<JsValue, JsValue> {
        let variants: Vec<ItemSummaryJs> = self
            .engine
            .sde()
            .meta_variants(type_id)
            .into_iter()
            .map(|tid| self.summarize_type(tid))
            .collect();
        to_js(&variants)
    }

    /// Return differing dogma attributes between `base_type_id` (currently fitted) and each
    /// candidate variant in `variant_type_ids`, formatted with units and better/worse sentiment.
    pub fn get_variant_diffs(
        &self,
        base_type_id: u32,
        variant_type_ids: Vec<u32>,
    ) -> Result<JsValue, JsValue> {
        let sde = self.engine.sde();
        let mut out: BTreeMap<u32, Vec<variant_diff::VariantAttrDiffJs>> = BTreeMap::new();
        for tid in variant_type_ids {
            if tid == base_type_id {
                continue;
            }
            out.insert(tid, variant_diff::compute_variant_diffs(sde, base_type_id, tid));
        }
        to_js(&out)
    }

    /// Return all published EVE Implant Sets grouped by family (Amulet, Ascendancy, Asklepian,
    /// Crystal, Genolution, etc.) and containing only the grades that actually exist in this SDE
    /// (ordered Low-grade -> Mid-grade -> High-grade).
    pub fn get_implant_sets(&self) -> Result<JsValue, JsValue> {
        #[derive(Serialize)]
        struct ImplantSetGradeJs {
            grade: String,
            implants: Vec<ItemSummaryJs>,
        }
        #[derive(Serialize)]
        struct ImplantSetFamilyJs {
            family: String,
            grades: Vec<ImplantSetGradeJs>,
        }

        const PIECES: &[&str] = &["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Omega"];
        let sde = self.engine.sde();
        // family -> grade -> Vec<(slot, type_id)>
        let mut grouped: BTreeMap<String, BTreeMap<&'static str, Vec<(u32, u32)>>> = BTreeMap::new();

        for t in sde.numeric.types.values() {
            if !t.published || t.category_id != categories::IMPLANT {
                continue;
            }
            let name = sde.type_name(t.type_id);
            let slot = sde
                .base_attr(t.type_id, attrs::IMPLANTNESS)
                .map(|v| v.round() as u32)
                .unwrap_or(0);
            if slot == 0 || slot > 10 {
                continue;
            }

            if name.starts_with("Genolution Core Augmentation CA-") {
                grouped
                    .entry("Genolution".to_string())
                    .or_default()
                    .entry("Core (CA-1..4)")
                    .or_default()
                    .push((slot, t.type_id));
                continue;
            }

            let (grade, rest) = if let Some(r) = name.strip_prefix("Low-grade ") {
                ("Low-grade", r)
            } else if let Some(r) = name.strip_prefix("Mid-grade ") {
                ("Mid-grade", r)
            } else if let Some(r) = name.strip_prefix("High-grade ") {
                ("High-grade", r)
            } else {
                continue;
            };

            if let Some((family, piece)) = rest.rsplit_once(' ') {
                if !family.is_empty() && PIECES.contains(&piece) {
                    grouped
                        .entry(family.to_string())
                        .or_default()
                        .entry(grade)
                        .or_default()
                        .push((slot, t.type_id));
                }
            }
        }

        let grade_order = |g: &str| -> u8 {
            match g {
                "Low-grade" => 0,
                "Mid-grade" => 1,
                "High-grade" => 2,
                _ => 3,
            }
        };

        let mut families: Vec<ImplantSetFamilyJs> = grouped
            .into_iter()
            .filter_map(|(family, grade_map)| {
                let mut grades: Vec<(u8, ImplantSetGradeJs)> = grade_map
                    .into_iter()
                    .filter(|(_, items)| items.len() >= 4)
                    .map(|(grade, mut items)| {
                        items.sort_by_key(|&(slot, tid)| (slot, tid));
                        let implants = items
                            .into_iter()
                            .map(|(_, tid)| self.summarize_type(tid))
                            .collect();
                        (
                            grade_order(grade),
                            ImplantSetGradeJs {
                                grade: grade.to_string(),
                                implants,
                            },
                        )
                    })
                    .collect();
                if grades.is_empty() {
                    return None;
                }
                grades.sort_by_key(|(ord, _)| *ord);
                Some(ImplantSetFamilyJs {
                    family,
                    grades: grades.into_iter().map(|(_, g)| g).collect(),
                })
            })
            .collect();

        families.sort_by(|a, b| a.family.cmp(&b.family));
        to_js(&families)
    }

    /// Return compatible charges for a module `type_id`.
    pub fn get_compatible_charges(&self, module_type_id: u32) -> Result<JsValue, JsValue> {
        let charges: Vec<ItemSummaryJs> = self
            .engine
            .sde()
            .compatible_charges(module_type_id)
            .into_iter()
            .map(|tid| self.summarize_type(tid))
            .collect();
        to_js(&charges)
    }

    /// Return Pyfa-style grouped compatible charges for a module `type_id`
    /// (top-level groups sorted Long Range -> Short Range for turret ammo, with T1+Faction
    /// submenus sorted Less Damage -> More Damage, standalone T2 combat ammo leaves, and
    /// ore-grouped mining crystals sorted Asteroids -> Moon Ores -> Triglavian/Abyssal).
    pub fn get_grouped_charges(&self, module_type_id: u32) -> Result<JsValue, JsValue> {
        to_js(&self.compute_grouped_charges(module_type_id))
    }
}

impl WasmDogmaEngine {
    fn compute_grouped_charges(&self, module_type_id: u32) -> GroupedChargesJs {
        let sde = self.engine.sde();
        let charge_ids = sde.compatible_charges(module_type_id);
        if charge_ids.is_empty() {
            return GroupedChargesJs {
                top_label: None,
                bottom_label: None,
                groups: Vec::new(),
            };
        }

        let total_damage = |tid: u32| -> f64 {
            sde.base_attr(tid, attrs::EM_DAMAGE).unwrap_or(0.0)
                + sde.base_attr(tid, attrs::THERMAL_DAMAGE).unwrap_or(0.0)
                + sde.base_attr(tid, attrs::KINETIC_DAMAGE).unwrap_or(0.0)
                + sde.base_attr(tid, attrs::EXPLOSIVE_DAMAGE).unwrap_or(0.0)
        };
        let range_mult = |tid: u32| -> f64 {
            sde.base_attr(tid, attrs::WEAPON_RANGE_MULTIPLIER)
                .filter(|v| *v > 0.0)
                .unwrap_or(1.0)
        };
        let falloff_mult = |tid: u32| -> f64 {
            sde.base_attr(tid, attrs::FALLOFF_MULTIPLIER)
                .filter(|v| *v > 0.0)
                .unwrap_or(1.0)
        };
        let cap_bonus = |tid: u32| -> f64 {
            sde.base_attr(tid, attrs::CAPACITOR_BONUS).unwrap_or(0.0)
        };

        let mut min_rm = f64::INFINITY;
        let mut max_rm = f64::NEG_INFINITY;
        let mut min_cap = f64::INFINITY;
        let mut max_cap = f64::NEG_INFINITY;
        for &tid in &charge_ids {
            let rm = range_mult(tid);
            min_rm = min_rm.min(rm);
            max_rm = max_rm.max(rm);
            let cb = cap_bonus(tid);
            if cb > 0.0 {
                min_cap = min_cap.min(cb);
                max_cap = max_cap.max(cb);
            }
        }
        let has_varying_range = max_rm - min_rm > 1e-6;
        let has_varying_cap = max_cap > 0.0 && (max_cap - min_cap > 1e-6);

        let is_mining_crystal = |tid: u32| -> bool {
            sde.numeric
                .types
                .get(&tid)
                .map(|r| {
                    r.group_id == eve_dogma_core::constants::groups::MINING_CRYSTAL
                        || r.group_id == eve_dogma_core::constants::groups::MERCOXIT_MINING_CRYSTAL
                })
                .unwrap_or(false)
        };
        let all_mining_crystals = charge_ids.iter().all(|&tid| is_mining_crystal(tid));

        let charge_set: HashSet<u32> = charge_ids.iter().copied().collect();
        let mut grouped: HashMap<u32, Vec<u32>> = HashMap::new();

        for &tid in &charge_ids {
            let rec = &sde.numeric.types[&tid];
            let crystal = is_mining_crystal(tid);
            // Tech II combat ammo (Spike, Javelin, Hail, Barrage, Scorch, Fury, Precision, etc.)
            // stands as its own top-level leaf entry, just like in Pyfa.
            // Mining crystals, however, group both T1 and T2 (Type A/B/C I & II) under their ore category.
            if !crystal && rec.meta_group_id == Some(2) {
                grouped.entry(tid).or_default().push(tid);
                continue;
            }
            let parent = rec.variation_parent_type_id.unwrap_or(tid);
            let group_key = if charge_set.contains(&parent)
                && (crystal
                    || sde
                        .numeric
                        .types
                        .get(&parent)
                        .and_then(|p| p.meta_group_id)
                        != Some(2))
            {
                parent
            } else {
                tid
            };
            grouped.entry(group_key).or_default().push(tid);
        }

        let mining_crystal_label = |rep_name: &str| -> String {
            if let Some(prefix) = rep_name.split(" Mining Crystal").next() {
                let trimmed = prefix.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
            rep_name.to_string()
        };

        let mining_crystal_ore_rank = |label: &str| -> u8 {
            let l = label.to_lowercase();
            // 1. Standard Asteroids: simplest -> most specialized
            if l.starts_with("simple") {
                0
            } else if l.starts_with("coherent") {
                1
            } else if l.starts_with("variegated") {
                2
            } else if l.starts_with("complex") {
                3
            } else if l.starts_with("mercoxit") {
                4
            } else if l.starts_with("erratic") {
                5
            } else if l.contains("asteroid") && !l.contains("abyssal") && !l.contains("triglavian") {
                6
            // 2. Moon Ores: simplest (R4 Ubiquitous) -> most specialized (R64 Exceptional)
            } else if l.starts_with("ubiquitous") {
                10
            } else if l.starts_with("common") {
                11
            } else if l.starts_with("uncommon") {
                12
            } else if l.starts_with("rare") {
                13
            } else if l.starts_with("exceptional") {
                14
            } else if l.contains("moon") {
                15
            // 3. Triglavian / Abyssal Asteroids last
            } else if l.contains("abyssal") || l.contains("triglavian") {
                20
            } else {
                30
            }
        };

        let crystal_variant_rank = |tid: u32| -> (u8, u8) {
            let name = sde.type_name(tid).to_lowercase();
            let letter_rank = if name.contains("type a") {
                0
            } else if name.contains("type b") {
                1
            } else if name.contains("type c") {
                2
            } else {
                3
            };
            let tier_rank = if sde
                .numeric
                .types
                .get(&tid)
                .and_then(|r| r.meta_group_id)
                == Some(2)
                || name.ends_with(" ii")
            {
                1
            } else {
                0
            };
            (letter_rank, tier_rank)
        };

        struct GroupSortEntry {
            rep_id: u32,
            is_t2: bool,
            ore_rank: u8,
            eff_range: f64,
            raw_range: f64,
            base_dmg: f64,
            cap_val: f64,
            group: ChargeGroupJs,
        }

        let mut entries: Vec<GroupSortEntry> = grouped
            .into_iter()
            .map(|(rep_id, mut tids)| {
                let mut min_d = f64::INFINITY;
                let mut max_d = f64::NEG_INFINITY;
                for &tid in &tids {
                    let d = total_damage(tid);
                    min_d = min_d.min(d);
                    max_d = max_d.max(d);
                }
                let has_varying_dmg = max_d > 0.0 && (max_d - min_d > 1e-6);
                let group_is_crystal = is_mining_crystal(rep_id);

                tids.sort_by(|&a, &b| {
                    if group_is_crystal {
                        return crystal_variant_rank(a)
                            .cmp(&crystal_variant_rank(b))
                            .then_with(|| sde.type_name(a).cmp(&sde.type_name(b)));
                    }
                    let ta = &sde.numeric.types[&a];
                    let tb = &sde.numeric.types[&b];
                    if has_varying_dmg {
                        total_damage(a)
                            .partial_cmp(&total_damage(b))
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| {
                                SdeBundle::meta_group_sort_rank(ta.meta_group_id)
                                    .cmp(&SdeBundle::meta_group_sort_rank(tb.meta_group_id))
                            })
                            .then_with(|| sde.type_name(a).cmp(&sde.type_name(b)))
                    } else {
                        SdeBundle::meta_group_sort_rank(ta.meta_group_id)
                            .cmp(&SdeBundle::meta_group_sort_rank(tb.meta_group_id))
                            .then_with(|| {
                                sde.base_attr(a, attrs::META_LEVEL)
                                    .unwrap_or(0.0)
                                    .partial_cmp(&sde.base_attr(b, attrs::META_LEVEL).unwrap_or(0.0))
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                            .then_with(|| sde.type_name(a).cmp(&sde.type_name(b)))
                    }
                });

                let (sub_top_label, sub_bottom_label) = if tids.len() > 1 && has_varying_dmg {
                    (Some("Less Damage"), Some("More Damage"))
                } else {
                    (None, None)
                };

                let rep_rec = &sde.numeric.types[&rep_id];
                let rm = range_mult(rep_id);
                let fm = falloff_mult(rep_id);
                let variants: Vec<ItemSummaryJs> =
                    tids.into_iter().map(|tid| self.summarize_type(tid)).collect();
                let raw_label = sde.type_name(rep_id);
                let label = if group_is_crystal {
                    mining_crystal_label(&raw_label)
                } else {
                    raw_label
                };
                let ore_rank = if group_is_crystal {
                    mining_crystal_ore_rank(&label)
                } else {
                    255
                };

                GroupSortEntry {
                    rep_id,
                    is_t2: rep_rec.meta_group_id == Some(2),
                    ore_rank,
                    eff_range: rm * fm,
                    raw_range: rm,
                    base_dmg: total_damage(rep_id),
                    cap_val: cap_bonus(rep_id),
                    group: ChargeGroupJs {
                        label,
                        sub_top_label,
                        sub_bottom_label,
                        variants,
                    },
                }
            })
            .collect();

        if all_mining_crystals {
            entries.sort_by(|a, b| {
                a.ore_rank
                    .cmp(&b.ore_rank)
                    .then_with(|| a.group.label.cmp(&b.group.label))
            });
        } else if has_varying_range {
            entries.sort_by(|a, b| {
                b.eff_range
                    .partial_cmp(&a.eff_range)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| {
                        b.raw_range
                            .partial_cmp(&a.raw_range)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .then_with(|| {
                        a.base_dmg
                            .partial_cmp(&b.base_dmg)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .then_with(|| a.group.label.cmp(&b.group.label))
                    .then_with(|| a.rep_id.cmp(&b.rep_id))
            });
        } else if has_varying_cap {
            entries.sort_by(|a, b| {
                a.cap_val
                    .partial_cmp(&b.cap_val)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.group.label.cmp(&b.group.label))
            });
        } else {
            entries.sort_by(|a, b| {
                a.is_t2
                    .cmp(&b.is_t2)
                    .then_with(|| a.group.label.cmp(&b.group.label))
            });
        }

        let (top_label, bottom_label) = if all_mining_crystals {
            (None, None)
        } else if has_varying_range {
            (Some("Long Range"), Some("Short Range"))
        } else if has_varying_cap {
            (Some("Small"), Some("Large"))
        } else {
            (None, None)
        };

        GroupedChargesJs {
            top_label,
            bottom_label,
            groups: entries.into_iter().map(|e| e.group).collect(),
        }
    }
}

#[wasm_bindgen]
impl WasmDogmaEngine {

    /// Calculate full `ShipStats` snapshot for a `FitState` passed as JS object.
    pub fn calculate_fit(&self, fit_js: JsValue) -> Result<JsValue, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        let stats = self.engine.calculate(&fit);
        to_js(&stats)
    }

    /// Calculate full `ShipStats` snapshot resolving `fit.projected_fits` and `fit.command_fits`
    /// against `library_fits_js` (`FitState[]`) so real hull, skill, rig, and Mindlink bonuses apply.
    pub fn calculate_fit_with_context(
        &self,
        fit_js: JsValue,
        library_fits_js: JsValue,
    ) -> Result<JsValue, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        let library_fits: Vec<FitState> = from_js(library_fits_js)?;
        let (proj_fits, cmd_fits) = resolve_external_fits(&fit, &library_fits);
        let stats = self
            .engine
            .calculate_with_external(&fit, &proj_fits, &cmd_fits);
        to_js(&stats)
    }

    /// Evaluate Pyfa-style combat & capacitor graph series for `source_fits_js` (`FitState[]`)
    /// given `library_fits_js` (for resolving projected/command links) and `request_js` (`GraphRequest`).
    pub fn compute_fit_graphs(
        &self,
        source_fits_js: JsValue,
        library_fits_js: JsValue,
        request_js: JsValue,
    ) -> Result<JsValue, JsValue> {
        let source_fits: Vec<FitState> = from_js(source_fits_js)?;
        let library_fits: Vec<FitState> = from_js(library_fits_js)?;
        let req: GraphRequest = from_js(request_js)?;

        let mut series: Vec<GraphSeries> = Vec::with_capacity(source_fits.len());
        for fit in &source_fits {
            let (proj_fits, cmd_fits) = resolve_external_fits(fit, &library_fits);
            let (_, profile) = self
                .engine
                .calculate_with_graph_profile(fit, &proj_fits, &cmd_fits);
            series.push(evaluate_graph_series(&profile, &req));
        }
        to_js(&series)
    }

    /// Compare a fit evaluated against `self` (current SDE) vs `baseline` (comparison SDE).
    pub fn compare_fit_vs(
        &self,
        baseline: &WasmDogmaEngine,
        fit_js: JsValue,
    ) -> Result<JsValue, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        let base_stats = baseline.engine.calculate(&fit);
        let curr_stats = self.engine.calculate(&fit);
        let delta = StatsDelta::compute(&base_stats, &curr_stats);
        to_js(&delta)
    }

    /// Compare a fit (including its linked Projected and Command saved fits) across two SDE builds.
    pub fn compare_fit_vs_with_context(
        &self,
        baseline: &WasmDogmaEngine,
        fit_js: JsValue,
        library_fits_js: JsValue,
    ) -> Result<JsValue, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        let library_fits: Vec<FitState> = from_js(library_fits_js)?;
        let (proj_fits, cmd_fits) = resolve_external_fits(&fit, &library_fits);
        let base_stats = baseline
            .engine
            .calculate_with_external(&fit, &proj_fits, &cmd_fits);
        let curr_stats = self
            .engine
            .calculate_with_external(&fit, &proj_fits, &cmd_fits);
        let delta = StatsDelta::compute(&base_stats, &curr_stats);
        to_js(&delta)
    }

    /// Parse EFT text into `{ fit, warnings }`.
    pub fn parse_eft(&self, eft_text: &str) -> Result<JsValue, JsValue> {
        let (fit, warnings) = parse_eft(eft_text, self.engine.sde())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        to_js(&EftParseResponseJs { fit, warnings })
    }

    /// Serialize `FitState` into EFT text.
    pub fn export_eft(&self, fit_js: JsValue) -> Result<String, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        Ok(export_eft(&fit, self.engine.sde()))
    }

    /// Parse EVE DNA string into `FitState`.
    pub fn parse_dna(&self, dna_text: &str) -> Result<JsValue, JsValue> {
        let fit = parse_dna(dna_text, self.engine.sde())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        to_js(&fit)
    }

    /// Parse Pyfa / EVE Online XML export (`<fittings>...</fittings>`) into `{ fits, warnings }`.
    pub fn parse_xml(&self, xml_text: &str) -> Result<JsValue, JsValue> {
        let res = parse_xml(xml_text, self.engine.sde())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        to_js(&res)
    }

    /// Export `FitState` into EVE DNA string.
    pub fn export_dna(&self, fit_js: JsValue) -> Result<String, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        Ok(export_dna(&fit))
    }

    /// Encode `FitState` to `#fit=...` compressed URL fragment with length warning flag.
    pub fn encode_share_hash(
        &self,
        fit_js: JsValue,
        base_url_len: usize,
    ) -> Result<JsValue, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        let res = encode_share_hash(&fit, base_url_len, None)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        to_js(&res)
    }

    /// Decode `#fit=...` compressed URL fragment back to `FitState`.
    pub fn decode_share_hash(&self, hash: &str) -> Result<JsValue, JsValue> {
        let fit = decode_share_hash(hash).map_err(|e| JsValue::from_str(&e.to_string()))?;
        to_js(&fit)
    }

    /// Export an entire `FitLibrary` to a `.zip` byte array (EFT folder tree + `library.json`).
    pub fn export_library_zip(&self, library_js: JsValue) -> Result<Vec<u8>, JsValue> {
        let library: FitLibrary = from_js(library_js)?;
        export_library_zip(&library, self.engine.sde())
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Import a `.zip` byte array into `{ library, used_manifest, warnings }`.
    pub fn import_library_zip(&self, zip_bytes: &[u8]) -> Result<JsValue, JsValue> {
        let res = import_library_zip(zip_bytes, self.engine.sde())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        to_js(&res)
    }

    fn summarize_type(&self, type_id: u32) -> ItemSummaryJs {
        let sde = self.engine.sde();
        let rec = &sde.numeric.types[&type_id];
        let group_name = sde
            .strings
            .group_names
            .get(&rec.group_id)
            .cloned()
            .unwrap_or_default();
        let parent = rec.variation_parent_type_id.unwrap_or(type_id);
        let variation_count = self.variation_counts.get(&parent).copied().unwrap_or(1);
        let rig_size = sde
            .base_attr(type_id, attrs::RIG_SIZE)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        let max_group_fitted = sde
            .base_attr(type_id, attrs::MAX_GROUP_FITTED)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        let fits_to_ship_type = sde
            .base_attr(type_id, attrs::FITS_TO_SHIP_TYPE)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        let subsystem_slot = sde
            .base_attr(type_id, attrs::SUBSYSTEM_SLOT)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        let implant_slot = sde
            .base_attr(type_id, attrs::IMPLANTNESS)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        let booster_slot = sde
            .base_attr(type_id, attrs::BOOSTERNESS)
            .filter(|v| *v > 0.0)
            .map(|v| v.round() as u32);
        ItemSummaryJs {
            type_id,
            name: sde.type_name(type_id),
            group_id: rec.group_id,
            group_name,
            category_id: rec.category_id,
            market_group_id: rec.market_group_id,
            slot: sde.slot_for_type(type_id),
            meta_level: sde.base_attr(type_id, attrs::META_LEVEL).unwrap_or(0.0),
            meta_group_id: rec.meta_group_id,
            meta_group_name: SdeBundle::meta_group_label(rec.meta_group_id),
            variation_count,
            is_active: sde.is_active_module(type_id),
            is_overheatable: sde.is_overheatable(type_id),
            uses_turret_hardpoint: sde.has_effect(type_id, effects::TURRET_FITTED),
            uses_launcher_hardpoint: sde.has_effect(type_id, effects::LAUNCHER_FITTED),
            rig_size,
            max_group_fitted,
            max_group_active: sde.max_group_active(type_id),
            is_cloak: sde.is_cloaking_device(type_id),
            fits_to_ship_type,
            subsystem_slot,
            volume: rec.volume,
            drone_bandwidth: sde.base_attr(type_id, attrs::DRONE_BANDWIDTH_USED).unwrap_or(0.0),
            implant_slot,
            booster_slot,
            is_fighter: rec.category_id == categories::FIGHTER,
            cpu: sde.base_attr(type_id, attrs::CPU).unwrap_or(0.0),
            power: sde.base_attr(type_id, attrs::POWER).unwrap_or(0.0),
            calibration: sde.base_attr(type_id, attrs::UPGRADE_COST).unwrap_or(0.0),
        }
    }
}

fn resolve_external_fits(
    fit: &FitState,
    library_fits: &[FitState],
) -> (Vec<(FitState, u32)>, Vec<(FitState, u32)>) {
    let by_id: HashMap<&str, &FitState> = library_fits
        .iter()
        .map(|f| (f.id.as_str(), f))
        .collect();

    let resolve_ref = |fit_id: &str| -> Option<FitState> {
        if fit_id == fit.id {
            Some(fit.clone())
        } else {
            by_id.get(fit_id).map(|f| (*f).clone())
        }
    };

    let proj: Vec<(FitState, u32)> = fit
        .projected_fits
        .iter()
        .filter(|r| r.active && r.count > 0)
        .filter_map(|r| resolve_ref(r.fit_id.as_str()).map(|f| (f, r.count)))
        .collect();

    let cmd: Vec<(FitState, u32)> = fit
        .command_fits
        .iter()
        .filter(|r| r.active && r.count > 0)
        .filter_map(|r| resolve_ref(r.fit_id.as_str()).map(|f| (f, r.count)))
        .collect();

    (proj, cmd)
}

fn from_js<T: serde::de::DeserializeOwned>(value: JsValue) -> Result<T, JsValue> {
    let json_str = js_sys::JSON::stringify(&value)
        .map_err(|e| JsValue::from_str(&format!("Failed to stringify JS value: {e:?}")))?
        .as_string()
        .ok_or_else(|| JsValue::from_str("JS value did not stringify to JSON"))?;
    serde_json::from_str(&json_str)
        .map_err(|e| JsValue::from_str(&format!("Invalid input payload: {e}")))
}

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    let json_str = serde_json::to_string(value)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {e}")))?;
    js_sys::JSON::parse(&json_str)
        .map_err(|e| JsValue::from_str(&format!("JSON.parse error: {e:?}")))
}

#[wasm_bindgen]
impl WasmDogmaEngine {
    /// Export `effect_id -> effect_category` JSON map from this engine so legacy
    /// Fuzzwork `.csv.bz2` SDEs (which omit `effectCategory`) resolve exact categories.
    pub fn export_effect_categories_json(&self) -> String {
        let map: HashMap<u32, u32> = self
            .engine
            .sde()
            .numeric
            .dogma_effects
            .iter()
            .map(|(&id, eff)| (id, eff.effect_category))
            .collect();
        serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
    }
}

/// Compile 9 Fuzzwork CSV (or `.csv.bz2`) files directly in WebAssembly into a
/// compact gzip-compressed postcard `SdeBundle` suitable for IndexedDB caching.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn compile_fuzzwork_sde(
    build: u32,
    label: &str,
    release_date: &str,
    inv_categories: &[u8],
    inv_groups: &[u8],
    inv_market_groups: &[u8],
    inv_meta_types: &[u8],
    inv_types: &[u8],
    dgm_attribute_types: &[u8],
    dgm_effects: &[u8],
    dgm_type_attributes: &[u8],
    dgm_type_effects: &[u8],
    fallback_effect_categories_json: Option<String>,
) -> Result<Vec<u8>, JsValue> {
    let fallback: Option<HashMap<u32, u32>> = match fallback_effect_categories_json {
        Some(ref raw) if !raw.trim().is_empty() => serde_json::from_str(raw).ok(),
        _ => None,
    };

    let inputs = eve_dogma_core::fuzzwork::FuzzworkCsvInputs {
        inv_categories,
        inv_groups,
        inv_market_groups,
        inv_meta_types,
        inv_types,
        dgm_attribute_types,
        dgm_effects,
        dgm_type_attributes,
        dgm_type_effects,
    };

    let bundle = eve_dogma_core::fuzzwork::compile_fuzzwork_csv_sde(
        &inputs,
        build,
        label.to_string(),
        release_date.to_string(),
        fallback.as_ref(),
    )
    .map_err(|e| JsValue::from_str(&format!("Fuzzwork SDE compile error: {e}")))?;

    bundle
        .to_gzip_bytes()
        .map_err(|e| JsValue::from_str(&format!("SDE gzip error: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mining_crystals_group_t1_and_t2_and_sort_asteroids_moon_triglavian() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../web-ui/public/sde/sde-3857798.bin.zst");
        if !path.exists() {
            return;
        }
        let bytes = std::fs::read(&path).unwrap();
        let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
        let name_idx = sde.build_name_index();
        let dcsm2 = name_idx["modulated deep core strip miner ii"];
        let wasm = WasmDogmaEngine {
            engine: DogmaEngine::new(sde),
            market_group_items: HashMap::new(),
            variation_counts: HashMap::new(),
        };

        let grouped = wasm.compute_grouped_charges(dcsm2);
        let labels: Vec<&str> = grouped.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "Simple Asteroid",
                "Coherent Asteroid",
                "Variegated Asteroid",
                "Complex Asteroid",
                "Mercoxit Asteroid",
                "Erratic Ore",
                "Ubiquitous Moon",
                "Common Moon",
                "Uncommon Moon",
                "Rare Moon",
                "Exceptional Moon",
                "Abyssal Asteroid",
            ]
        );

        // Every ore category must contain all 6 variants (Type A/B/C I & II), with zero orphaned T2 leaves
        for g in &grouped.groups {
            assert_eq!(
                g.variants.len(),
                6,
                "Ore category '{}' should contain 6 crystals (A/B/C I & II), got {:?}",
                g.label,
                g.variants.iter().map(|v| &v.name).collect::<Vec<_>>()
            );
            let names: Vec<&str> = g.variants.iter().map(|v| v.name.as_str()).collect();
            assert!(names[0].ends_with("Type A I"), "got {}", names[0]);
            assert!(names[1].ends_with("Type A II"), "got {}", names[1]);
            assert!(names[2].ends_with("Type B I"), "got {}", names[2]);
            assert!(names[3].ends_with("Type B II"), "got {}", names[3]);
            assert!(names[4].ends_with("Type C I"), "got {}", names[4]);
            assert!(names[5].ends_with("Type C II"), "got {}", names[5]);
        }
    }
}
