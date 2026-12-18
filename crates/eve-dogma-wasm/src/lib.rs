//! Thin `wasm-bindgen` wrapper exposing `eve-dogma-core` and `eve-fit-formats` to the browser.

use eve_dogma_core::{
    constants::{attrs, categories},
    DogmaEngine, FitState, SdeBundle, SlotType, StatsDelta,
};
use eve_fit_formats::{
    decode_share_hash, encode_share_hash, export_dna, export_eft, export_library_zip,
    import_library_zip, parse_dna, parse_eft, FitLibrary,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct SdeMetadataJs {
    build: u32,
    label: String,
    release_date: String,
    type_count: usize,
    ship_count: usize,
}

#[derive(Serialize)]
struct ItemSummaryJs {
    type_id: u32,
    name: String,
    group_id: u32,
    group_name: String,
    category_id: u32,
    slot: Option<SlotType>,
    meta_level: f64,
    is_active: bool,
    is_overheatable: bool,
    cpu: f64,
    power: f64,
    calibration: f64,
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
}

#[wasm_bindgen]
impl WasmDogmaEngine {
    /// Decompress a `.bin.zst` SDE bundle and instantiate a `WasmDogmaEngine`.
    #[wasm_bindgen(constructor)]
    pub fn from_zstd_bytes(bytes: &[u8]) -> Result<WasmDogmaEngine, JsValue> {
        let sde = SdeBundle::from_zstd_bytes(bytes)
            .map_err(|e| JsValue::from_str(&format!("SDE load error: {e}")))?;
        Ok(Self {
            engine: DogmaEngine::new(sde),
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
        })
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
        let max_results = limit.unwrap_or(150);

        let mut results: Vec<ItemSummaryJs> = sde
            .numeric
            .types
            .values()
            .filter(|t| t.published && t.category_id != categories::SHIP && t.category_id != categories::SKILL)
            .filter(|t| {
                if let Some(ref sf) = slot_filter {
                    if sf == "Charge" {
                        return t.category_id == categories::CHARGE;
                    }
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
                        return false;
                    }
                }
                if q.is_empty() {
                    return true;
                }
                let name = sde.type_name(t.type_id).to_lowercase();
                let group = sde
                    .strings
                    .group_names
                    .get(&t.group_id)
                    .map(|g| g.to_lowercase())
                    .unwrap_or_default();
                q.split_whitespace()
                    .all(|tok| name.contains(tok) || group.contains(tok))
            })
            .map(|t| self.summarize_type(t.type_id))
            .collect();

        results.sort_by(|a, b| a.group_name.cmp(&b.group_name).then_with(|| a.name.cmp(&b.name)));
        results.truncate(max_results);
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
        let mut map = std::collections::BTreeMap::new();
        if let Some(td) = self.engine.sde().numeric.type_dogma.get(&type_id) {
            for &(aid, val) in &td.attributes {
                map.insert(aid, val);
            }
        }
        to_js(&map)
    }

    /// Return meta variants for a module `type_id` (for right-click variant swapping).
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

    /// Calculate full `ShipStats` snapshot for a `FitState` passed as JS object.
    pub fn calculate_fit(&self, fit_js: JsValue) -> Result<JsValue, JsValue> {
        let fit: FitState = from_js(fit_js)?;
        let stats = self.engine.calculate(&fit);
        to_js(&stats)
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
        ItemSummaryJs {
            type_id,
            name: sde.type_name(type_id),
            group_id: rec.group_id,
            group_name,
            category_id: rec.category_id,
            slot: sde.slot_for_type(type_id),
            meta_level: sde.base_attr(type_id, attrs::META_LEVEL).unwrap_or(0.0),
            is_active: sde.is_active_module(type_id),
            is_overheatable: sde.is_overheatable(type_id),
            cpu: sde.base_attr(type_id, attrs::CPU).unwrap_or(0.0),
            power: sde.base_attr(type_id, attrs::POWER).unwrap_or(0.0),
            calibration: sde.base_attr(type_id, attrs::UPGRADE_COST).unwrap_or(0.0),
        }
    }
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
