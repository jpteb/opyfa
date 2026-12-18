//! CCP SDE (SQLite & YAML) compilation with aggressive table/category stripping.

pub mod jsonl;
pub mod sample;

use anyhow::{Context, Result};
use eve_dogma_core::constants::categories;
use eve_dogma_core::{
    CategoryRecord, DogmaAttributeRecord, DogmaEffectRecord, GroupRecord, MarketGroupRecord,
    ModifierDomain, ModifierFunc, ModifierInfo, ModifierOp, SdeBundle, SdeManifest, SdeManifestEntry,
    SdeNumericData, SdeStrings, TypeDogma, TypeRecord, SDE_BUNDLE_FORMAT_VERSION,
};
use rusqlite::Connection;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

/// Parse CCP `dogmaEffects.modifierInfo` YAML string into typed `ModifierInfo` entries.
pub fn parse_modifier_info_yaml(raw: &str) -> Vec<ModifierInfo> {
    #[derive(Deserialize)]
    struct RawMod {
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

    let Ok(items) = serde_saphyr::from_str::<Vec<RawMod>>(raw) else {
        return Vec::new();
    };

    items
        .into_iter()
        .filter_map(|m| {
            let domain = match m.domain.as_deref()? {
                "itemID" => ModifierDomain::Item,
                "shipID" => ModifierDomain::Ship,
                "charID" => ModifierDomain::Char,
                "otherID" => ModifierDomain::Other,
                "targetID" => ModifierDomain::Target,
                "structureID" => ModifierDomain::Structure,
                _ => return None,
            };
            let func = match m.func.as_deref()? {
                "ItemModifier" => ModifierFunc::ItemModifier,
                "LocationModifier" => ModifierFunc::LocationModifier,
                "LocationGroupModifier" => ModifierFunc::LocationGroupModifier,
                "LocationRequiredSkillModifier" => ModifierFunc::LocationRequiredSkillModifier,
                "OwnerRequiredSkillModifier" => ModifierFunc::OwnerRequiredSkillModifier,
                _ => return None,
            };
            let op = ModifierOp::from_ccp_code(m.operation?)?;
            Some(ModifierInfo {
                domain,
                func,
                modified_attribute_id: m.modified_attribute_id?,
                modifying_attribute_id: m.modifying_attribute_id?,
                operation: op,
                group_id: m.group_id,
                skill_type_id: m.skill_type_id,
            })
        })
        .collect()
}

/// Compile a CCP / Fuzzwork SQLite SDE into a stripped `SdeBundle`.
pub fn compile_sqlite_sde(
    sqlite_path: &Path,
    build: u32,
    label: String,
    release_date: String,
) -> Result<SdeBundle> {
    let conn = Connection::open(sqlite_path)
        .with_context(|| format!("opening SQLite SDE at {}", sqlite_path.display()))?;

    let allowed_cats: HashSet<u32> = categories::FITTING_CATEGORIES.iter().copied().collect();
    let mut numeric = SdeNumericData::default();
    let mut strings = SdeStrings::default();

    // 1. Categories
    {
        let mut stmt = conn.prepare(
            "SELECT categoryID, categoryName, published FROM invCategories",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get::<_, i32>(2).unwrap_or(0) != 0,
            ))
        })?;
        for row in rows {
            let (cid, name, published) = row?;
            if allowed_cats.contains(&cid) {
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
    }

    // 2. Groups (filtered to allowed categories)
    let mut group_to_cat: HashMap<u32, u32> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT groupID, categoryID, groupName, published FROM invGroups",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, i32>(3).unwrap_or(0) != 0,
            ))
        })?;
        for row in rows {
            let (gid, cid, name, published) = row?;
            if allowed_cats.contains(&cid) {
                group_to_cat.insert(gid, cid);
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
    }

    // 3. Meta variation parents (if invMetaTypes exists)
    let mut meta_map: HashMap<u32, (Option<u32>, Option<u32>)> = HashMap::new();
    if let Ok(mut stmt) =
        conn.prepare("SELECT typeID, parentTypeID, metaGroupID FROM invMetaTypes")
    {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, Option<u32>>(1)?,
                r.get::<_, Option<u32>>(2)?,
            ))
        }) {
            for row in rows.flatten() {
                meta_map.insert(row.0, (row.1, row.2));
            }
        }
    }

    // 4. Types (filtered to fitting-relevant groups; strips skins, blueprints, lore, etc.)
    let mut retained_types: HashSet<u32> = HashSet::new();
    let mut used_market_groups: HashSet<u32> = HashSet::new();
    {
        let mut stmt = conn.prepare(
            "SELECT typeID, groupID, typeName, mass, volume, capacity, marketGroupID, published FROM invTypes",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(5)?.unwrap_or(0.0),
                r.get::<_, Option<u32>>(6)?,
                r.get::<_, i32>(7).unwrap_or(0) != 0,
            ))
        })?;
        for row in rows {
            let (tid, gid, name, mass, volume, capacity, mgid, published) = row?;
            let Some(&cid) = group_to_cat.get(&gid) else {
                continue;
            };
            if !published {
                continue;
            }
            retained_types.insert(tid);
            if let Some(m) = mgid {
                used_market_groups.insert(m);
            }
            let (parent_tid, meta_gid) = meta_map.get(&tid).copied().unwrap_or((None, None));
            numeric.types.insert(
                tid,
                TypeRecord {
                    type_id: tid,
                    group_id: gid,
                    category_id: cid,
                    market_group_id: mgid,
                    mass,
                    volume,
                    capacity,
                    radius: 0.0,
                    meta_group_id: meta_gid,
                    variation_parent_type_id: parent_tid,
                    published,
                },
            );
            strings.type_names.insert(tid, name);
        }
    }

    // 5. Market groups (walk ancestors of used_market_groups)
    let mut all_mgs: HashMap<u32, (Option<u32>, bool, String)> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT marketGroupID, parentGroupID, marketGroupName, hasTypes FROM invMarketGroups",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, Option<u32>>(1)?,
                r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, i32>(3).unwrap_or(0) != 0,
            ))
        }) {
            for row in rows.flatten() {
                all_mgs.insert(row.0, (row.1, row.3, row.2));
            }
        }
    }
    let mut keep_mgs = used_market_groups.clone();
    for mg in used_market_groups {
        let mut cur = Some(mg);
        while let Some(id) = cur {
            keep_mgs.insert(id);
            cur = all_mgs.get(&id).and_then(|v| v.0);
        }
    }
    for mg in keep_mgs {
        if let Some((parent, has_types, name)) = all_mgs.get(&mg) {
            numeric.market_groups.insert(
                mg,
                MarketGroupRecord {
                    market_group_id: mg,
                    parent_group_id: *parent,
                    has_types: *has_types,
                },
            );
            strings.market_group_names.insert(mg, name.clone());
        }
    }

    // 6. Dogma Attributes
    {
        let mut stmt = conn.prepare(
            "SELECT attributeID, attributeName, defaultValue, highIsGood, stackable, unitID FROM dgmAttributeTypes",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
                r.get::<_, i32>(3).unwrap_or(1) != 0,
                r.get::<_, i32>(4).unwrap_or(1) != 0,
                r.get::<_, Option<u32>>(5)?,
            ))
        })?;
        for row in rows {
            let (aid, name, default_value, high_is_good, stackable, unit_id) = row?;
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

    // 7. Type Dogma Attributes & Effects (filtered to retained_types)
    let mut used_effects: HashSet<u32> = HashSet::new();
    {
        let mut stmt = conn.prepare(
            "SELECT typeID, attributeID, COALESCE(valueFloat, valueInt) FROM dgmTypeAttributes",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
            ))
        })?;
        for row in rows {
            let (tid, aid, val) = row?;
            if retained_types.contains(&tid) {
                numeric
                    .type_dogma
                    .entry(tid)
                    .or_insert_with(TypeDogma::default)
                    .attributes
                    .push((aid, val));
            }
        }
    }
    {
        let mut stmt = conn.prepare("SELECT typeID, effectID, isDefault FROM dgmTypeEffects")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, i32>(2).unwrap_or(0) != 0,
            ))
        })?;
        for row in rows {
            let (tid, eid, is_def) = row?;
            if retained_types.contains(&tid) {
                used_effects.insert(eid);
                numeric
                    .type_dogma
                    .entry(tid)
                    .or_insert_with(TypeDogma::default)
                    .effects
                    .push((eid, is_def));
            }
        }
    }

    // 8. Dogma Effects (only those referenced by retained types)
    {
        let mut stmt = conn.prepare(
            "SELECT effectID, effectCategory, isAssistance, isOffensive, dischargeAttributeID, durationAttributeID, rangeAttributeID, falloffAttributeID, trackingSpeedAttributeID, modifierInfo FROM dgmEffects",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, i32>(2).unwrap_or(0) != 0,
                r.get::<_, i32>(3).unwrap_or(0) != 0,
                r.get::<_, Option<u32>>(4)?,
                r.get::<_, Option<u32>>(5)?,
                r.get::<_, Option<u32>>(6)?,
                r.get::<_, Option<u32>>(7)?,
                r.get::<_, Option<u32>>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })?;
        for row in rows {
            let (eid, ecat, is_assist, is_off, disch, dur, range, falloff, track, mod_yaml) = row?;
            if !used_effects.contains(&eid) {
                continue;
            }
            let modifiers = mod_yaml
                .as_deref()
                .map(parse_modifier_info_yaml)
                .unwrap_or_default();
            numeric.dogma_effects.insert(
                eid,
                DogmaEffectRecord {
                    effect_id: eid,
                    effect_category: ecat,
                    is_assistance: is_assist,
                    is_offensive: is_off,
                    discharge_attribute_id: disch,
                    duration_attribute_id: dur,
                    range_attribute_id: range,
                    falloff_attribute_id: falloff,
                    tracking_speed_attribute_id: track,
                    modifiers,
                },
            );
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

/// Write an `SdeBundle` as `postcard` + `zstd` compressed binary file. Returns file size in bytes.
pub fn write_bundle_zstd(bundle: &SdeBundle, output_path: &Path, level: i32) -> Result<u64> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let raw = bundle
        .to_postcard_bytes()
        .context("serializing SDE bundle with postcard")?;
    let compressed =
        zstd::bulk::compress(&raw, level).context("compressing SDE bundle with zstd")?;
    fs::write(output_path, &compressed)
        .with_context(|| format!("writing {}", output_path.display()))?;
    Ok(compressed.len() as u64)
}

/// Create or update `sde-manifest.json` with a new/updated `SdeManifestEntry`.
pub fn upsert_manifest(manifest_path: &Path, entry: SdeManifestEntry) -> Result<SdeManifest> {
    let mut manifest = if manifest_path.exists() {
        let txt = fs::read_to_string(manifest_path)?;
        serde_json::from_str::<SdeManifest>(&txt).unwrap_or(SdeManifest {
            latest_build: entry.build,
            builds: Vec::new(),
        })
    } else {
        SdeManifest {
            latest_build: entry.build,
            builds: Vec::new(),
        }
    };

    manifest.builds.retain(|b| b.build != entry.build);
    manifest.builds.push(entry);
    manifest.builds.sort_by(|a, b| b.build.cmp(&a.build));
    manifest.latest_build = manifest
        .builds
        .first()
        .map(|b| b.build)
        .unwrap_or_default();

    if let Some(parent) = manifest_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&manifest)?;
    fs::write(manifest_path, json)?;
    Ok(manifest)
}
