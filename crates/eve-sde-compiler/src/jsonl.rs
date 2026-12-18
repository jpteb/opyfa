//! Compiler for CCP's official Tranquility JSONL Static Data Export (`eve-online-static-data-<build>-jsonl.zip`).

use anyhow::{Context, Result};
use eve_dogma_core::constants::categories;
use eve_dogma_core::{
    CategoryRecord, DogmaAttributeRecord, DogmaEffectRecord, GroupRecord, MarketGroupRecord,
    ModifierDomain, ModifierFunc, ModifierInfo, ModifierOp, SdeBundle, SdeNumericData, SdeStrings,
    TypeDogma, TypeRecord, SDE_BUNDLE_FORMAT_VERSION,
};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use zip::ZipArchive;

const MARKET_GROUP_FILAMENTS: u32 = 2456;

#[derive(Deserialize)]
struct LocalizedText {
    #[serde(default)]
    en: String,
}

#[derive(Deserialize)]
struct RawSdeMeta {
    #[serde(rename = "buildNumber")]
    build_number: u32,
    #[serde(rename = "releaseDate")]
    release_date: String,
}

#[derive(Deserialize)]
struct RawCategory {
    #[serde(rename = "_key")]
    id: u32,
    name: Option<LocalizedText>,
    #[serde(default)]
    published: bool,
}

#[derive(Deserialize)]
struct RawGroup {
    #[serde(rename = "_key")]
    id: u32,
    #[serde(rename = "categoryID")]
    category_id: u32,
    name: Option<LocalizedText>,
    #[serde(default)]
    published: bool,
}

#[derive(Deserialize)]
struct RawMarketGroup {
    #[serde(rename = "_key")]
    id: u32,
    #[serde(rename = "parentGroupID")]
    parent_group_id: Option<u32>,
    #[serde(rename = "hasTypes", default)]
    has_types: bool,
    name: Option<LocalizedText>,
}

#[derive(Deserialize)]
struct RawType {
    #[serde(rename = "_key")]
    id: u32,
    #[serde(rename = "groupID")]
    group_id: u32,
    #[serde(rename = "marketGroupID")]
    market_group_id: Option<u32>,
    #[serde(rename = "metaGroupID")]
    meta_group_id: Option<u32>,
    #[serde(rename = "variationParentTypeID")]
    variation_parent_type_id: Option<u32>,
    #[serde(default)]
    mass: f64,
    #[serde(default)]
    volume: f64,
    #[serde(default)]
    capacity: f64,
    #[serde(default)]
    radius: f64,
    #[serde(default)]
    published: bool,
    name: Option<LocalizedText>,
}

#[derive(Deserialize)]
struct RawDogmaAttribute {
    #[serde(rename = "_key")]
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(rename = "defaultValue", default)]
    default_value: f64,
    #[serde(rename = "highIsGood", default = "default_true")]
    high_is_good: bool,
    #[serde(default = "default_true")]
    stackable: bool,
    #[serde(rename = "unitID")]
    unit_id: Option<u32>,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct RawModifierInfo {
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

#[derive(Deserialize)]
struct RawDogmaEffect {
    #[serde(rename = "_key")]
    id: u32,
    #[serde(rename = "effectCategoryID", default)]
    effect_category: u32,
    #[serde(rename = "isAssistance", default)]
    is_assistance: bool,
    #[serde(rename = "isOffensive", default)]
    is_offensive: bool,
    #[serde(rename = "dischargeAttributeID")]
    discharge_attribute_id: Option<u32>,
    #[serde(rename = "durationAttributeID")]
    duration_attribute_id: Option<u32>,
    #[serde(rename = "rangeAttributeID")]
    range_attribute_id: Option<u32>,
    #[serde(rename = "falloffAttributeID")]
    falloff_attribute_id: Option<u32>,
    #[serde(rename = "trackingSpeedAttributeID")]
    tracking_speed_attribute_id: Option<u32>,
    #[serde(rename = "modifierInfo", default)]
    modifier_info: Vec<RawModifierInfo>,
}

#[derive(Deserialize)]
struct RawTypeDogmaAttr {
    #[serde(rename = "attributeID")]
    attribute_id: u32,
    value: f64,
}

#[derive(Deserialize)]
struct RawTypeDogmaEffect {
    #[serde(rename = "effectID")]
    effect_id: u32,
    #[serde(rename = "isDefault", default)]
    is_default: bool,
}

#[derive(Deserialize)]
struct RawTypeDogma {
    #[serde(rename = "_key")]
    type_id: u32,
    #[serde(rename = "dogmaAttributes", default)]
    dogma_attributes: Vec<RawTypeDogmaAttr>,
    #[serde(rename = "dogmaEffects", default)]
    dogma_effects: Vec<RawTypeDogmaEffect>,
}

fn read_jsonl_lines<T: for<'de> Deserialize<'de>>(
    archive: &mut ZipArchive<File>,
    filename: &str,
    mut on_item: impl FnMut(T),
) -> Result<()> {
    let entry = archive
        .by_name(filename)
        .with_context(|| format!("missing `{filename}` inside CCP JSONL zip"))?;
    let reader = BufReader::new(entry);
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(parsed) = serde_json::from_str::<T>(&line) {
            on_item(parsed);
        }
    }
    Ok(())
}

fn convert_modifier(m: RawModifierInfo) -> Option<ModifierInfo> {
    let domain = match m.domain.as_deref()? {
        "itemID" => ModifierDomain::Item,
        "shipID" => ModifierDomain::Ship,
        "charID" => ModifierDomain::Char,
        "otherID" => ModifierDomain::Other,
        "targetID" | "target" => ModifierDomain::Target,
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
}

/// Compile an official CCP Tranquility JSONL SDE zip archive into a compact `SdeBundle`.
pub fn compile_jsonl_zip(zip_path: &Path, label_override: Option<String>) -> Result<SdeBundle> {
    let file = File::open(zip_path)
        .with_context(|| format!("opening CCP JSONL SDE zip at {}", zip_path.display()))?;
    let mut archive = ZipArchive::new(file)?;

    // 1. Metadata (_sde.jsonl)
    let mut build = 0u32;
    let mut release_date = String::new();
    read_jsonl_lines::<RawSdeMeta>(&mut archive, "_sde.jsonl", |meta| {
        build = meta.build_number;
        release_date = meta
            .release_date
            .split('T')
            .next()
            .unwrap_or(&meta.release_date)
            .to_string();
    })?;
    let label = label_override.unwrap_or_else(|| {
        if !release_date.is_empty() {
            format!("Tranquility {release_date}")
        } else {
            format!("Tranquility {build}")
        }
    });

    let allowed_cats: HashSet<u32> = categories::FITTING_CATEGORIES.iter().copied().collect();
    let mut numeric = SdeNumericData::default();
    let mut strings = SdeStrings::default();

    // 2. Market groups (load all first so we can identify Filaments & walk ancestor chains)
    let mut all_mgs: HashMap<u32, (Option<u32>, bool, String)> = HashMap::new();
    read_jsonl_lines::<RawMarketGroup>(&mut archive, "marketGroups.jsonl", |mg| {
        let name = mg.name.map(|n| n.en).unwrap_or_default();
        all_mgs.insert(mg.id, (mg.parent_group_id, mg.has_types, name));
    })?;

    // Compute all marketGroupIDs descending from Filaments (2456)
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

    // 3. Categories
    let mut all_cats: HashMap<u32, (bool, String)> = HashMap::new();
    read_jsonl_lines::<RawCategory>(&mut archive, "categories.jsonl", |c| {
        let name = c.name.map(|n| n.en).unwrap_or_default();
        all_cats.insert(c.id, (c.published, name));
    })?;

    // 4. Groups
    let mut all_groups: HashMap<u32, (u32, bool, String)> = HashMap::new();
    read_jsonl_lines::<RawGroup>(&mut archive, "groups.jsonl", |g| {
        let name = g.name.map(|n| n.en).unwrap_or_default();
        all_groups.insert(g.id, (g.category_id, g.published, name));
    })?;

    // 5. Types (retain ALL published fitting-category items + published Filaments)
    let mut retained_types: HashSet<u32> = HashSet::new();
    let mut used_groups: HashSet<u32> = HashSet::new();
    let mut used_cats: HashSet<u32> = HashSet::new();
    let mut used_mgs: HashSet<u32> = HashSet::new();

    read_jsonl_lines::<RawType>(&mut archive, "types.jsonl", |t| {
        if !t.published {
            return;
        }
        let Some(&(cid, _, _)) = all_groups.get(&t.group_id) else {
            return;
        };
        let is_filament = t
            .market_group_id
            .map(|mg| filament_mgs.contains(&mg))
            .unwrap_or(false);
        if !allowed_cats.contains(&cid) && !is_filament {
            return;
        }

        retained_types.insert(t.id);
        used_groups.insert(t.group_id);
        used_cats.insert(cid);
        if let Some(mg) = t.market_group_id {
            used_mgs.insert(mg);
        }

        numeric.types.insert(
            t.id,
            TypeRecord {
                type_id: t.id,
                group_id: t.group_id,
                category_id: cid,
                market_group_id: t.market_group_id,
                mass: t.mass,
                volume: t.volume,
                capacity: t.capacity,
                radius: t.radius,
                meta_group_id: t.meta_group_id,
                variation_parent_type_id: t.variation_parent_type_id,
                published: t.published,
            },
        );
        strings
            .type_names
            .insert(t.id, t.name.map(|n| n.en).unwrap_or_default());
    })?;

    for cid in used_cats {
        if let Some((published, name)) = all_cats.get(&cid) {
            numeric.categories.insert(
                cid,
                CategoryRecord {
                    category_id: cid,
                    published: *published,
                },
            );
            strings.category_names.insert(cid, name.clone());
        }
    }

    for gid in used_groups {
        if let Some((cid, published, name)) = all_groups.get(&gid) {
            numeric.groups.insert(
                gid,
                GroupRecord {
                    group_id: gid,
                    category_id: *cid,
                    published: *published,
                },
            );
            strings.group_names.insert(gid, name.clone());
        }
    }

    // Retain all ancestor marketGroups of retained types
    let mut keep_mgs = used_mgs.clone();
    for mg in used_mgs {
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

    // 6. Type Dogma (only for retained types)
    let mut used_effects: HashSet<u32> = HashSet::new();
    let mut used_attrs: HashSet<u32> = HashSet::new();
    read_jsonl_lines::<RawTypeDogma>(&mut archive, "typeDogma.jsonl", |td| {
        if !retained_types.contains(&td.type_id) {
            return;
        }
        let attributes: Vec<(u32, f64)> = td
            .dogma_attributes
            .into_iter()
            .map(|a| {
                used_attrs.insert(a.attribute_id);
                (a.attribute_id, a.value)
            })
            .collect();
        let effects: Vec<(u32, bool)> = td
            .dogma_effects
            .into_iter()
            .map(|e| {
                used_effects.insert(e.effect_id);
                (e.effect_id, e.is_default)
            })
            .collect();
        numeric
            .type_dogma
            .insert(td.type_id, TypeDogma { attributes, effects });
    })?;

    // 7. Dogma Effects (only those referenced by retained types)
    read_jsonl_lines::<RawDogmaEffect>(&mut archive, "dogmaEffects.jsonl", |ef| {
        if !used_effects.contains(&ef.id) {
            return;
        }
        let modifiers: Vec<ModifierInfo> = ef
            .modifier_info
            .into_iter()
            .filter_map(convert_modifier)
            .collect();
        for m in &modifiers {
            used_attrs.insert(m.modified_attribute_id);
            used_attrs.insert(m.modifying_attribute_id);
        }
        numeric.dogma_effects.insert(
            ef.id,
            DogmaEffectRecord {
                effect_id: ef.id,
                effect_category: ef.effect_category,
                is_assistance: ef.is_assistance,
                is_offensive: ef.is_offensive,
                discharge_attribute_id: ef.discharge_attribute_id,
                duration_attribute_id: ef.duration_attribute_id,
                range_attribute_id: ef.range_attribute_id,
                falloff_attribute_id: ef.falloff_attribute_id,
                tracking_speed_attribute_id: ef.tracking_speed_attribute_id,
                modifiers,
            },
        );
    })?;

    // 8. Dogma Attributes (only attributes referenced by retained types or effects)
    read_jsonl_lines::<RawDogmaAttribute>(&mut archive, "dogmaAttributes.jsonl", |a| {
        if !used_attrs.contains(&a.id) {
            return;
        }
        numeric.dogma_attributes.insert(
            a.id,
            DogmaAttributeRecord {
                attribute_id: a.id,
                default_value: a.default_value,
                high_is_good: a.high_is_good,
                stackable: a.stackable,
                unit_id: a.unit_id,
            },
        );
        strings.attribute_names.insert(a.id, a.name);
    })?;

    Ok(SdeBundle {
        format_version: SDE_BUNDLE_FORMAT_VERSION,
        build,
        label,
        release_date,
        numeric,
        strings,
    })
}
