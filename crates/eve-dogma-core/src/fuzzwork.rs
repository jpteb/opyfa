//! Pure-Rust WASM-compatible compiler for historical Fuzzwork EVE SDE dumps.
//!
//! Supports both:
//! - Modern 2026+ Fuzzwork CSV dumps (`https://www.fuzzwork.co.uk/dump/<build>_<ts>/csv/*.csv`,
//!   with JSON `modifierInfo` and numeric `effectCategory`).
//! - Legacy 2019–2025 Fuzzwork CSV.BZ2 dumps (`https://www.fuzzwork.co.uk/dump/old/sde-YYYYMMDD-TRANQUILITY/*.csv.bz2`,
//!   bzip2-compressed, with flat YAML `modifierInfo` and `"None"` `effectCategory` resolved via
//!   the active SDE's effect-category lookup table + fallback heuristics).

use crate::constants::{categories, effects};
use crate::sde::{
    CategoryRecord, DogmaAttributeRecord, DogmaEffectRecord, GroupRecord, MarketGroupRecord,
    ModifierDomain, ModifierFunc, ModifierInfo, ModifierOp, SdeBundle, SdeError, SdeNumericData,
    SdeStrings, TypeDogma, TypeRecord, SDE_BUNDLE_FORMAT_VERSION,
};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::Read;

const MARKET_GROUP_FILAMENTS: u32 = 2456;
const ATTR_RADIUS: u32 = 162;

/// Raw bytes (plain `.csv` or bzip2-compressed `.csv.bz2`) of the 9 Fuzzwork tables
/// required to compile a complete fitting-ready `SdeBundle`.
pub struct FuzzworkCsvInputs<'a> {
    pub inv_categories: &'a [u8],
    pub inv_groups: &'a [u8],
    pub inv_market_groups: &'a [u8],
    pub inv_meta_types: &'a [u8],
    pub inv_types: &'a [u8],
    pub dgm_attribute_types: &'a [u8],
    pub dgm_effects: &'a [u8],
    pub dgm_type_attributes: &'a [u8],
    pub dgm_type_effects: &'a [u8],
}

fn decode_maybe_bz2(bytes: &[u8], table_name: &str) -> Result<Vec<u8>, SdeError> {
    let mut raw = if bytes.len() >= 3 && &bytes[0..3] == b"BZh" {
        let mut decoder = bzip2_rs::DecoderReader::new(bytes);
        let mut out = Vec::new();
        decoder
            .read_to_end(&mut out)
            .map_err(|e| SdeError::Decompress(format!("{table_name} bzip2 error: {e}")))?;
        out
    } else {
        bytes.to_vec()
    };

    // Strip UTF-8 BOM if present (2026 Fuzzwork CSVs begin with EF BB BF)
    if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        raw.drain(0..3);
    }
    Ok(raw)
}

fn is_null_cell(s: &str) -> bool {
    let t = s.trim();
    t.is_empty() || t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("null")
}

fn parse_opt_u32(s: &str) -> Option<u32> {
    let t = s.trim();
    if is_null_cell(t) {
        return None;
    }
    if let Ok(v) = t.parse::<u32>() {
        return Some(v);
    }
    t.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v as u32)
}

fn parse_opt_i32(s: &str) -> Option<i32> {
    let t = s.trim();
    if is_null_cell(t) {
        return None;
    }
    if let Ok(v) = t.parse::<i32>() {
        return Some(v);
    }
    t.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v as i32)
}

fn parse_opt_f64(s: &str) -> Option<f64> {
    let t = s.trim();
    if is_null_cell(t) {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_bool(s: &str, default: bool) -> bool {
    let t = s.trim();
    if is_null_cell(t) {
        return default;
    }
    matches!(t, "1" | "true" | "True" | "TRUE")
}

fn build_header_map(headers: &csv::StringRecord) -> HashMap<String, usize> {
    headers
        .iter()
        .enumerate()
        .map(|(i, h)| (h.trim().trim_start_matches('\u{feff}').to_string(), i))
        .collect()
}

fn cell<'a>(rec: &'a csv::StringRecord, cols: &HashMap<String, usize>, name: &str) -> &'a str {
    cols.get(name)
        .and_then(|&idx| rec.get(idx))
        .unwrap_or("")
}

#[derive(Deserialize)]
struct RawModifierJson {
    domain: Option<String>,
    func: Option<String>,
    #[serde(rename = "modifiedAttributeID")]
    modified_attribute_id: Option<u32>,
    #[serde(rename = "modifyingAttributeID")]
    modifying_attribute_id: Option<u32>,
    operation: Option<i32>,
    #[serde(rename = "groupID")]
    group_id: Option<u32>,
    #[serde(rename = "skillTypeID")]
    skill_type_id: Option<u32>,
}

fn make_modifier(
    domain_str: Option<&str>,
    func_str: Option<&str>,
    modified_attr: Option<u32>,
    modifying_attr: Option<u32>,
    operation_code: Option<i32>,
    group_id: Option<u32>,
    skill_type_id: Option<u32>,
) -> Option<ModifierInfo> {
    let domain = match domain_str? {
        "itemID" => ModifierDomain::Item,
        "shipID" => ModifierDomain::Ship,
        "charID" => ModifierDomain::Char,
        "otherID" => ModifierDomain::Other,
        "targetID" | "target" => ModifierDomain::Target,
        "structureID" => ModifierDomain::Structure,
        _ => return None,
    };
    let func = match func_str? {
        "ItemModifier" => ModifierFunc::ItemModifier,
        "LocationModifier" => ModifierFunc::LocationModifier,
        "LocationGroupModifier" => ModifierFunc::LocationGroupModifier,
        "LocationRequiredSkillModifier" => ModifierFunc::LocationRequiredSkillModifier,
        "OwnerRequiredSkillModifier" => ModifierFunc::OwnerRequiredSkillModifier,
        _ => return None,
    };
    let operation = ModifierOp::from_ccp_code(operation_code?)?;
    Some(ModifierInfo {
        domain,
        func,
        modified_attribute_id: modified_attr?,
        modifying_attribute_id: modifying_attr?,
        operation,
        group_id,
        skill_type_id,
    })
}

/// Parse Fuzzwork `dgmEffects.modifierInfo` in either JSON (`[{...}]`, 2026+) or flat YAML
/// list-of-maps (`- domain: ...`, 2019–2025).
pub fn parse_fuzzwork_modifier_info(raw: &str) -> Vec<ModifierInfo> {
    let trimmed = raw.trim();
    if is_null_cell(trimmed) || trimmed.starts_with("null") {
        return Vec::new();
    }

    // 1. JSON array format (2026+ Fuzzwork CSVs)
    if trimmed.starts_with('[') {
        if let Ok(items) = serde_json::from_str::<Vec<RawModifierJson>>(trimmed) {
            return items
                .into_iter()
                .filter_map(|m| {
                    make_modifier(
                        m.domain.as_deref(),
                        m.func.as_deref(),
                        m.modified_attribute_id,
                        m.modifying_attribute_id,
                        m.operation,
                        m.group_id,
                        m.skill_type_id,
                    )
                })
                .collect();
        }
        return Vec::new();
    }

    // 2. Flat YAML list-of-maps format (2019–2025 Fuzzwork .csv.bz2)
    let mut out = Vec::new();
    let mut domain: Option<String> = None;
    let mut func: Option<String> = None;
    let mut modified_attr: Option<u32> = None;
    let mut modifying_attr: Option<u32> = None;
    let mut operation: Option<i32> = None;
    let mut group_id: Option<u32> = None;
    let mut skill_type_id: Option<u32> = None;
    let mut has_fields = false;

    let flush = |out: &mut Vec<ModifierInfo>,
                 domain: &mut Option<String>,
                 func: &mut Option<String>,
                 modified_attr: &mut Option<u32>,
                 modifying_attr: &mut Option<u32>,
                 operation: &mut Option<i32>,
                 group_id: &mut Option<u32>,
                 skill_type_id: &mut Option<u32>,
                 has_fields: &mut bool| {
        if *has_fields {
            if let Some(m) = make_modifier(
                domain.as_deref(),
                func.as_deref(),
                *modified_attr,
                *modifying_attr,
                *operation,
                *group_id,
                *skill_type_id,
            ) {
                out.push(m);
            }
        }
        *domain = None;
        *func = None;
        *modified_attr = None;
        *modifying_attr = None;
        *operation = None;
        *group_id = None;
        *skill_type_id = None;
        *has_fields = false;
    };

    for line in trimmed.lines() {
        let s = line.trim();
        if s.is_empty() || s == "..." || s == "---" {
            continue;
        }
        let kv = if let Some(rest) = s.strip_prefix("- ") {
            flush(
                &mut out,
                &mut domain,
                &mut func,
                &mut modified_attr,
                &mut modifying_attr,
                &mut operation,
                &mut group_id,
                &mut skill_type_id,
                &mut has_fields,
            );
            rest.trim()
        } else {
            s
        };
        let Some((k, v)) = kv.split_once(':') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim().trim_matches('"').trim_matches('\'');
        has_fields = true;
        match k {
            "domain" => domain = if is_null_cell(v) { None } else { Some(v.to_string()) },
            "func" => func = if is_null_cell(v) { None } else { Some(v.to_string()) },
            "modifiedAttributeID" => modified_attr = parse_opt_u32(v),
            "modifyingAttributeID" => modifying_attr = parse_opt_u32(v),
            "operation" => operation = parse_opt_i32(v),
            "groupID" => group_id = parse_opt_u32(v),
            "skillTypeID" => skill_type_id = parse_opt_u32(v),
            _ => {}
        }
    }
    flush(
        &mut out,
        &mut domain,
        &mut func,
        &mut modified_attr,
        &mut modifying_attr,
        &mut operation,
        &mut group_id,
        &mut skill_type_id,
        &mut has_fields,
    );

    out
}

fn infer_legacy_effect_category(
    effect_id: u32,
    effect_name: &str,
    is_offensive: bool,
    is_assistance: bool,
    duration_attr: Option<u32>,
    discharge_attr: Option<u32>,
    range_attr: Option<u32>,
    has_modifiers: bool,
) -> u32 {
    match effect_id {
        effects::LO_POWER
        | effects::HI_POWER
        | effects::MED_POWER
        | effects::RIG_SLOT
        | effects::SUBSYSTEM
        | 6306 // serviceSlot
        | effects::TURRET_FITTED
        | effects::LAUNCHER_FITTED => return effects::CAT_PASSIVE,
        effects::ONLINE => return effects::CAT_ONLINE,
        10 | 101 => return effects::CAT_TARGET, // targetAttack / useMissiles
        _ => {}
    }
    let lower = effect_name.to_ascii_lowercase();
    if lower.starts_with("overload") {
        return effects::CAT_OVERLOAD;
    }
    if duration_attr.is_some() || discharge_attr.is_some() {
        if is_offensive || is_assistance || range_attr.is_some() {
            return effects::CAT_TARGET;
        }
        return effects::CAT_ACTIVE;
    }
    if has_modifiers && (lower.contains("online") || lower.contains("bonus")) {
        return effects::CAT_ONLINE;
    }
    effects::CAT_PASSIVE
}

fn make_csv_reader(data: &[u8]) -> csv::Reader<&[u8]> {
    csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(data)
}

/// Compile 9 Fuzzwork CSV (or `.csv.bz2`) files into a stripped `SdeBundle`.
pub fn compile_fuzzwork_csv_sde(
    inputs: &FuzzworkCsvInputs<'_>,
    build: u32,
    label: String,
    release_date: String,
    fallback_effect_categories: Option<&HashMap<u32, u32>>,
) -> Result<SdeBundle, SdeError> {
    let allowed_cats: HashSet<u32> = categories::FITTING_CATEGORIES.iter().copied().collect();
    let mut numeric = SdeNumericData::default();
    let mut strings = SdeStrings::default();

    // 1. invMarketGroups (load all first so we can identify Filaments & walk ancestor chains)
    let mut all_mgs: HashMap<u32, (Option<u32>, bool, String)> = HashMap::new();
    {
        let raw = decode_maybe_bz2(inputs.inv_market_groups, "invMarketGroups")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("invMarketGroups header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(id) = parse_opt_u32(cell(&rec, &cols, "marketGroupID")) else {
                continue;
            };
            let parent = parse_opt_u32(cell(&rec, &cols, "parentGroupID"));
            let has_types = parse_bool(cell(&rec, &cols, "hasTypes"), false);
            let name = cell(&rec, &cols, "marketGroupName").to_string();
            all_mgs.insert(id, (parent, has_types, name));
        }
    }

    let mut filament_mgs: HashSet<u32> = HashSet::new();
    filament_mgs.insert(MARKET_GROUP_FILAMENTS);
    loop {
        let mut added = false;
        for (&id, &(parent, _, _)) in &all_mgs {
            if let Some(p) = parent {
                if filament_mgs.contains(&p) && filament_mgs.insert(id) {
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }

    // 2. invCategories
    let mut all_cats: HashMap<u32, (bool, String)> = HashMap::new();
    {
        let raw = decode_maybe_bz2(inputs.inv_categories, "invCategories")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("invCategories header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(id) = parse_opt_u32(cell(&rec, &cols, "categoryID")) else {
                continue;
            };
            let published = parse_bool(cell(&rec, &cols, "published"), false);
            let name = cell(&rec, &cols, "categoryName").to_string();
            all_cats.insert(id, (published, name));
        }
    }

    // 3. invGroups
    let mut all_groups: HashMap<u32, (u32, bool, String)> = HashMap::new();
    {
        let raw = decode_maybe_bz2(inputs.inv_groups, "invGroups")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("invGroups header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(id) = parse_opt_u32(cell(&rec, &cols, "groupID")) else {
                continue;
            };
            let Some(cat_id) = parse_opt_u32(cell(&rec, &cols, "categoryID")) else {
                continue;
            };
            let published = parse_bool(cell(&rec, &cols, "published"), false);
            let name = cell(&rec, &cols, "groupName").to_string();
            all_groups.insert(id, (cat_id, published, name));
        }
    }

    // 4. invMetaTypes (variation parent & meta group ID)
    let mut meta_by_type: HashMap<u32, (Option<u32>, Option<u32>)> = HashMap::new();
    {
        let raw = decode_maybe_bz2(inputs.inv_meta_types, "invMetaTypes")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("invMetaTypes header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(tid) = parse_opt_u32(cell(&rec, &cols, "typeID")) else {
                continue;
            };
            let parent = parse_opt_u32(cell(&rec, &cols, "parentTypeID"));
            let mg = parse_opt_u32(cell(&rec, &cols, "metaGroupID"));
            meta_by_type.insert(tid, (parent, mg));
        }
    }

    // 5. invTypes (retain published fitting categories + published Filaments)
    let mut retained_types: HashSet<u32> = HashSet::new();
    let mut used_groups: HashSet<u32> = HashSet::new();
    let mut used_cats: HashSet<u32> = HashSet::new();
    let mut used_mgs: HashSet<u32> = HashSet::new();
    {
        let raw = decode_maybe_bz2(inputs.inv_types, "invTypes")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("invTypes header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let published = parse_bool(cell(&rec, &cols, "published"), false);
            if !published {
                continue;
            }
            let Some(tid) = parse_opt_u32(cell(&rec, &cols, "typeID")) else {
                continue;
            };
            let Some(gid) = parse_opt_u32(cell(&rec, &cols, "groupID")) else {
                continue;
            };
            let Some(&(cid, _, _)) = all_groups.get(&gid) else {
                continue;
            };
            let market_group_id = parse_opt_u32(cell(&rec, &cols, "marketGroupID"));
            let is_filament = market_group_id
                .map(|mg| filament_mgs.contains(&mg))
                .unwrap_or(false);
            if !allowed_cats.contains(&cid) && !is_filament {
                continue;
            }

            retained_types.insert(tid);
            used_groups.insert(gid);
            used_cats.insert(cid);
            if let Some(mg) = market_group_id {
                used_mgs.insert(mg);
            }

            let (variation_parent_type_id, meta_group_id) =
                meta_by_type.get(&tid).copied().unwrap_or((None, None));
            let mass = parse_opt_f64(cell(&rec, &cols, "mass")).unwrap_or(0.0);
            let volume = parse_opt_f64(cell(&rec, &cols, "volume")).unwrap_or(0.0);
            let capacity = parse_opt_f64(cell(&rec, &cols, "capacity")).unwrap_or(0.0);
            let name = cell(&rec, &cols, "typeName").to_string();

            numeric.types.insert(
                tid,
                TypeRecord {
                    type_id: tid,
                    group_id: gid,
                    category_id: cid,
                    market_group_id,
                    meta_group_id,
                    variation_parent_type_id,
                    mass,
                    volume,
                    capacity,
                    radius: 0.0,
                    published,
                },
            );
            strings.type_names.insert(tid, name);
        }
    }

    // Walk marketGroup ancestor chains so tree roots are intact
    let mut mg_queue: Vec<u32> = used_mgs.iter().copied().collect();
    while let Some(mg_id) = mg_queue.pop() {
        if let Some(&(parent, _, _)) = all_mgs.get(&mg_id) {
            if let Some(p) = parent {
                if used_mgs.insert(p) {
                    mg_queue.push(p);
                }
            }
        }
    }

    for cid in used_cats {
        if let Some((published, name)) = all_cats.remove(&cid) {
            numeric.categories.insert(
                cid,
                CategoryRecord {
                    category_id: cid,
                    published,
                },
            );
            strings.category_names.insert(cid, name);
        }
    }
    for gid in used_groups {
        if let Some((cid, published, name)) = all_groups.remove(&gid) {
            numeric.groups.insert(
                gid,
                GroupRecord {
                    group_id: gid,
                    category_id: cid,
                    published,
                },
            );
            strings.group_names.insert(gid, name);
        }
    }
    for mg_id in used_mgs {
        if let Some((parent_group_id, has_types, name)) = all_mgs.remove(&mg_id) {
            numeric.market_groups.insert(
                mg_id,
                MarketGroupRecord {
                    market_group_id: mg_id,
                    parent_group_id,
                    has_types,
                },
            );
            strings.market_group_names.insert(mg_id, name);
        }
    }

    // 6. dgmTypeAttributes (only for retained types)
    let mut used_attrs: HashSet<u32> = HashSet::new();
    {
        let raw = decode_maybe_bz2(inputs.dgm_type_attributes, "dgmTypeAttributes")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("dgmTypeAttributes header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(tid) = parse_opt_u32(cell(&rec, &cols, "typeID")) else {
                continue;
            };
            if !retained_types.contains(&tid) {
                continue;
            }
            let Some(aid) = parse_opt_u32(cell(&rec, &cols, "attributeID")) else {
                continue;
            };
            let val = parse_opt_f64(cell(&rec, &cols, "valueFloat"))
                .or_else(|| parse_opt_f64(cell(&rec, &cols, "valueInt")));
            let Some(val) = val else {
                continue;
            };
            used_attrs.insert(aid);
            if aid == ATTR_RADIUS {
                if let Some(t) = numeric.types.get_mut(&tid) {
                    t.radius = val;
                }
            }
            numeric
                .type_dogma
                .entry(tid)
                .or_insert_with(TypeDogma::default)
                .attributes
                .push((aid, val));
        }
    }

    // 7. dgmTypeEffects (only for retained types)
    let mut used_effects: HashSet<u32> = HashSet::new();
    {
        let raw = decode_maybe_bz2(inputs.dgm_type_effects, "dgmTypeEffects")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("dgmTypeEffects header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(tid) = parse_opt_u32(cell(&rec, &cols, "typeID")) else {
                continue;
            };
            if !retained_types.contains(&tid) {
                continue;
            }
            let Some(eid) = parse_opt_u32(cell(&rec, &cols, "effectID")) else {
                continue;
            };
            let is_default = parse_bool(cell(&rec, &cols, "isDefault"), false);
            used_effects.insert(eid);
            numeric
                .type_dogma
                .entry(tid)
                .or_insert_with(TypeDogma::default)
                .effects
                .push((eid, is_default));
        }
    }

    // 8. dgmEffects (only effects referenced by retained types)
    {
        let raw = decode_maybe_bz2(inputs.dgm_effects, "dgmEffects")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("dgmEffects header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(eid) = parse_opt_u32(cell(&rec, &cols, "effectID")) else {
                continue;
            };
            if !used_effects.contains(&eid) {
                continue;
            }
            let effect_name = cell(&rec, &cols, "effectName");
            let is_assistance = parse_bool(cell(&rec, &cols, "isAssistance"), false);
            let is_offensive = parse_bool(cell(&rec, &cols, "isOffensive"), false);
            let discharge_attribute_id = parse_opt_u32(cell(&rec, &cols, "dischargeAttributeID"));
            let duration_attribute_id = parse_opt_u32(cell(&rec, &cols, "durationAttributeID"));
            let range_attribute_id = parse_opt_u32(cell(&rec, &cols, "rangeAttributeID"));
            let falloff_attribute_id = parse_opt_u32(cell(&rec, &cols, "falloffAttributeID"));
            let tracking_speed_attribute_id =
                parse_opt_u32(cell(&rec, &cols, "trackingSpeedAttributeID"));
            let modifiers = parse_fuzzwork_modifier_info(cell(&rec, &cols, "modifierInfo"));
            for m in &modifiers {
                used_attrs.insert(m.modified_attribute_id);
                used_attrs.insert(m.modifying_attribute_id);
            }

            let effect_category = parse_opt_u32(cell(&rec, &cols, "effectCategory"))
                .or_else(|| fallback_effect_categories.and_then(|map| map.get(&eid).copied()))
                .unwrap_or_else(|| {
                    infer_legacy_effect_category(
                        eid,
                        effect_name,
                        is_offensive,
                        is_assistance,
                        duration_attribute_id,
                        discharge_attribute_id,
                        range_attribute_id,
                        !modifiers.is_empty(),
                    )
                });

            numeric.dogma_effects.insert(
                eid,
                DogmaEffectRecord {
                    effect_id: eid,
                    effect_category,
                    is_assistance,
                    is_offensive,
                    discharge_attribute_id,
                    duration_attribute_id,
                    range_attribute_id,
                    falloff_attribute_id,
                    tracking_speed_attribute_id,
                    modifiers,
                },
            );
        }
    }

    // 9. dgmAttributeTypes (only attributes referenced by retained types or effects)
    {
        let raw = decode_maybe_bz2(inputs.dgm_attribute_types, "dgmAttributeTypes")?;
        let mut rdr = make_csv_reader(&raw);
        let cols = build_header_map(
            rdr.headers()
                .map_err(|e| SdeError::Decompress(format!("dgmAttributeTypes header: {e}")))?,
        );
        for rec in rdr.records().flatten() {
            let Some(aid) = parse_opt_u32(cell(&rec, &cols, "attributeID")) else {
                continue;
            };
            if !used_attrs.contains(&aid) {
                continue;
            }
            let name = cell(&rec, &cols, "attributeName").to_string();
            let default_value = parse_opt_f64(cell(&rec, &cols, "defaultValue")).unwrap_or(0.0);
            let high_is_good = parse_bool(cell(&rec, &cols, "highIsGood"), true);
            let stackable = parse_bool(cell(&rec, &cols, "stackable"), true);
            let unit_id = parse_opt_u32(cell(&rec, &cols, "unitID"));
            numeric.dogma_attributes.insert(
                aid,
                DogmaAttributeRecord {
                    attribute_id: aid,
                    default_value,
                    high_is_good,
                    stackable,
                    unit_id,
                },
            );
            strings.attribute_names.insert(aid, name);
        }
    }

    Ok(SdeBundle {
        format_version: SDE_BUNDLE_FORMAT_VERSION,
        build,
        label,
        release_date,
        numeric,
        strings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_and_yaml_modifier_info() {
        let json = r#"[{"domain": "shipID", "func": "ItemModifier", "modifiedAttributeID": 263, "modifyingAttributeID": 72, "operation": 2}]"#;
        let mods_json = parse_fuzzwork_modifier_info(json);
        assert_eq!(mods_json.len(), 1);
        assert_eq!(mods_json[0].domain, ModifierDomain::Ship);
        assert_eq!(mods_json[0].func, ModifierFunc::ItemModifier);
        assert_eq!(mods_json[0].modified_attribute_id, 263);
        assert_eq!(mods_json[0].modifying_attribute_id, 72);
        assert_eq!(mods_json[0].operation, ModifierOp::ModAdd);

        let yaml = "- domain: shipID\n  func: LocationGroupModifier\n  groupID: 55\n  modifiedAttributeID: 64\n  modifyingAttributeID: 213\n  operation: 6\n";
        let mods_yaml = parse_fuzzwork_modifier_info(yaml);
        assert_eq!(mods_yaml.len(), 1);
        assert_eq!(mods_yaml[0].domain, ModifierDomain::Ship);
        assert_eq!(mods_yaml[0].func, ModifierFunc::LocationGroupModifier);
        assert_eq!(mods_yaml[0].group_id, Some(55));
        assert_eq!(mods_yaml[0].modified_attribute_id, 64);
        assert_eq!(mods_yaml[0].modifying_attribute_id, 213);
        assert_eq!(mods_yaml[0].operation, ModifierOp::PostPercent);
    }

    #[test]
    fn compiles_minimal_fuzzwork_csvs_and_roundtrips_gzip() {
        let inputs = FuzzworkCsvInputs {
            inv_categories: b"categoryID,categoryName,iconID,published\n6,Ship,None,1\n7,Module,None,1\n",
            inv_groups: b"groupID,categoryID,groupName,published\n25,6,Frigate,1\n38,7,Shield Extender,1\n",
            inv_market_groups: b"marketGroupID,parentGroupID,marketGroupName,hasTypes\n4,None,Ships,0\n5,4,Frigates,1\n",
            inv_meta_types: b"typeID,parentTypeID,metaGroupID\n3831,3829,2\n",
            inv_types: b"typeID,groupID,typeName,mass,volume,capacity,published,marketGroupID\n587,25,Rifter,1067000,27289,140,1,5\n3831,38,Medium Shield Extender II,0,10,0,1,None\n",
            dgm_attribute_types: b"attributeID,attributeName,defaultValue,unitID,stackable,highIsGood\n72,capacityBonus,0,113,1,1\n263,shieldCapacity,0,113,1,1\n",
            dgm_effects: b"effectID,effectName,effectCategory,isOffensive,isAssistance,durationAttributeID,dischargeAttributeID,rangeAttributeID,falloffAttributeID,trackingSpeedAttributeID,modifierInfo\n21,shieldCapacityBonusOnline,None,0,0,None,None,None,None,None,\"- domain: shipID\n  func: ItemModifier\n  modifiedAttributeID: 263\n  modifyingAttributeID: 72\n  operation: 2\n\"\n",
            dgm_type_attributes: b"typeID,attributeID,valueInt,valueFloat\n587,263,None,450.0\n3831,72,None,1200.0\n",
            dgm_type_effects: b"typeID,effectID,isDefault\n3831,21,0\n",
        };
        let mut fallback = HashMap::new();
        fallback.insert(21u32, effects::CAT_ONLINE);

        let bundle = compile_fuzzwork_csv_sde(
            &inputs,
            20250707,
            "Tranquility 2025-07-07".to_string(),
            "2025-07-07".to_string(),
            Some(&fallback),
        )
        .expect("compile fuzzwork csvs");

        assert_eq!(bundle.numeric.types.len(), 2);
        assert_eq!(bundle.numeric.types[&3831].variation_parent_type_id, Some(3829));
        assert_eq!(bundle.numeric.types[&3831].meta_group_id, Some(2));
        assert_eq!(bundle.numeric.dogma_effects[&21].effect_category, effects::CAT_ONLINE);
        assert_eq!(bundle.numeric.dogma_effects[&21].modifiers.len(), 1);

        let gz = bundle.to_gzip_bytes().expect("gzip encode");
        let decoded = SdeBundle::from_bytes_auto(&gz).expect("auto decode gzip");
        assert_eq!(decoded.build, 20250707);
        assert_eq!(decoded.type_name(587), "Rifter");
    }
}
