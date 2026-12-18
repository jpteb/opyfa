//! Pyfa & EVE Online XML fitting format parser (`<fittings><fitting name="...">...</fitting></fittings>`).
//!
//! Supports:
//! - Single-fit and bulk multi-fit Pyfa / EVE client XML exports
//! - Localized EVE client strings (`<localized hint="Maelstrom">Maelstrom*</localized>`)
//! - Pyfa Abyssal / mutated modules (`base_type` + `mutated_attrs="cpu 38.5, damageMultiplier 1.18"`)
//! - `<description value="..."/>` with `<br>` newline conversion into `fit.notes`
//! - High/Mid/Low/Rig/Subsystem racks (ordered by slot index), Drone Bay (inactive by default),
//!   Fighter Bay, Cargo, Implants, and Boosters.

use eve_dogma_core::{
    constants::categories, CargoItem, FitState, FittedAugmentation, FittedDrone, FittedFighter,
    FittedModule, ModuleState, SdeBundle, SlotType,
};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum XmlError {
    #[error("XML input is empty")]
    Empty,
    #[error("XML parse error: {0}")]
    Malformed(String),
    #[error("No valid <fitting> entries found in XML")]
    NoFittings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XmlImportResult {
    pub fits: Vec<FitState>,
    pub warnings: Vec<String>,
}

/// Extract the official English item name from EVE client localized tags such as
/// `<localized hint="Maelstrom">Maelstrom*</localized>`, or return the input unchanged.
fn extract_localized_name(raw: &str) -> (String, Option<String>) {
    let trimmed = raw.trim();
    if let Some(hint_start) = trimmed.find("<localized hint=\"") {
        let after_prefix = &trimmed[hint_start + "<localized hint=\"".len()..];
        if let Some(hint_end) = after_prefix.find("\">") {
            let hint = after_prefix[..hint_end].trim().to_string();
            let rest = &after_prefix[hint_end + 2..];
            let fallback = rest
                .split("</localized>")
                .next()
                .map(|s| s.trim().trim_end_matches('*').trim().to_string())
                .filter(|s| !s.is_empty());
            return (hint, fallback);
        }
    }
    (trimmed.to_string(), None)
}

fn clean_eve_description(raw: &str) -> String {
    // Convert <br> / <BR> / <br/> to newlines, then strip remaining HTML tags and unescape &lt;/&gt;
    let mut s = raw
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("<BR/>", "\n")
        .replace("<BR />", "\n")
        .replace("<br>", "\n")
        .replace("<BR>", "\n");

    let mut stripped = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => stripped.push(ch),
            _ => {}
        }
    }
    s = stripped
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'");
    s.trim().to_string()
}

fn unescape_fit_name(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
}

fn read_attrs(tag: &BytesStart<'_>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for attr in tag.attributes().flatten() {
        let key = attr.key.as_ref().to_string();
        let val = attr
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| attr.value.into_owned());
        map.insert(key, val);
    }
    map
}

fn parse_slot_index(slot_str: &str) -> usize {
    slot_str
        .split_whitespace()
        .last()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(usize::MAX)
}

fn slot_from_xml_attr(slot_lower: &str) -> Option<SlotType> {
    if slot_lower.starts_with("hi slot") || slot_lower.starts_with("high slot") {
        Some(SlotType::High)
    } else if slot_lower.starts_with("med slot") || slot_lower.starts_with("medium slot") {
        Some(SlotType::Mid)
    } else if slot_lower.starts_with("low slot") || slot_lower.starts_with("lo slot") {
        Some(SlotType::Low)
    } else if slot_lower.starts_with("rig slot") {
        Some(SlotType::Rig)
    } else if slot_lower.starts_with("subsystem slot") || slot_lower.starts_with("sub system slot") {
        Some(SlotType::Subsystem)
    } else if slot_lower.starts_with("implant") {
        Some(SlotType::Implant)
    } else if slot_lower.starts_with("booster") {
        Some(SlotType::Booster)
    } else if slot_lower == "drone bay" {
        Some(SlotType::Drone)
    } else {
        None
    }
}

fn parse_mutated_attrs(
    raw: &str,
    attr_name_index: &HashMap<String, u32>,
) -> BTreeMap<u32, f64> {
    let mut out = BTreeMap::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut tokens = trimmed.split_whitespace();
        let Some(key) = tokens.next() else {
            continue;
        };
        let Some(val_str) = tokens.next() else {
            continue;
        };
        let Ok(val) = val_str.parse::<f64>() else {
            continue;
        };
        if !val.is_finite() {
            continue;
        }
        let attr_id = key
            .parse::<u32>()
            .ok()
            .or_else(|| attr_name_index.get(&key.to_lowercase()).copied());
        if let Some(aid) = attr_id {
            out.insert(aid, val);
        }
    }
    out
}

struct PendingHardware {
    slot_raw: String,
    type_name: String,
    base_type: Option<String>,
    mutated_attrs: Option<String>,
    qty: u32,
}

struct PendingFitting {
    name: String,
    ship_type_raw: Option<String>,
    description: Option<String>,
    hardware: Vec<PendingHardware>,
}

/// Parse a Pyfa / EVE Online XML fitting export containing one or more `<fitting>` entries.
pub fn parse_xml(xml_text: &str, sde: &SdeBundle) -> Result<XmlImportResult, XmlError> {
    let trimmed = xml_text.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return Err(XmlError::Empty);
    }

    let mut reader = Reader::from_str(trimmed);
    reader.config_mut().trim_text(true);

    let mut pending_fittings: Vec<PendingFitting> = Vec::new();
    let mut current: Option<PendingFitting> = None;

    let handle_hardware = |fit: &mut PendingFitting, attrs: HashMap<String, String>| {
        let type_name = attrs.get("type").cloned().unwrap_or_default();
        let base_type = attrs
            .get("base_type")
            .cloned()
            .filter(|s| !s.trim().is_empty());
        if type_name.trim().is_empty() && base_type.is_none() {
            return;
        }
        let slot_raw = attrs.get("slot").cloned().unwrap_or_default();
        let qty = attrs
            .get("qty")
            .and_then(|q| q.trim().parse::<u32>().ok())
            .filter(|&q| q > 0)
            .unwrap_or(1);
        let mutated_attrs = attrs
            .get("mutated_attrs")
            .cloned()
            .filter(|s| !s.trim().is_empty());
        fit.hardware.push(PendingHardware {
            slot_raw,
            type_name,
            base_type,
            mutated_attrs,
            qty,
        });
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag_name = e.name().as_ref().to_lowercase();
                let attrs = read_attrs(&e);
                match tag_name.as_str() {
                    "fitting" => {
                        let name = attrs
                            .get("name")
                            .map(|s| unescape_fit_name(s))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "Imported Fit".to_string());
                        current = Some(PendingFitting {
                            name,
                            ship_type_raw: None,
                            description: None,
                            hardware: Vec::new(),
                        });
                    }
                    "shiptype" => {
                        if let Some(fit) = current.as_mut() {
                            if let Some(val) = attrs.get("value") {
                                fit.ship_type_raw = Some(val.clone());
                            }
                        }
                    }
                    "description" => {
                        if let Some(fit) = current.as_mut() {
                            if let Some(val) = attrs.get("value") {
                                fit.description = Some(val.clone());
                            }
                        }
                    }
                    "hardware" => {
                        if let Some(fit) = current.as_mut() {
                            handle_hardware(fit, attrs);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let tag_name = e.name().as_ref().to_lowercase();
                let attrs = read_attrs(&e);
                match tag_name.as_str() {
                    "shiptype" => {
                        if let Some(fit) = current.as_mut() {
                            if let Some(val) = attrs.get("value") {
                                fit.ship_type_raw = Some(val.clone());
                            }
                        }
                    }
                    "description" => {
                        if let Some(fit) = current.as_mut() {
                            if let Some(val) = attrs.get("value") {
                                fit.description = Some(val.clone());
                            }
                        }
                    }
                    "hardware" => {
                        if let Some(fit) = current.as_mut() {
                            handle_hardware(fit, attrs);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let tag_name = e.name().as_ref().to_lowercase();
                if tag_name == "fitting" {
                    if let Some(fit) = current.take() {
                        pending_fittings.push(fit);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(XmlError::Malformed(err.to_string())),
            _ => {}
        }
    }

    if let Some(fit) = current.take() {
        pending_fittings.push(fit);
    }

    if pending_fittings.is_empty() {
        return Err(XmlError::NoFittings);
    }

    let name_index = sde.build_name_index();
    let attr_name_index: HashMap<String, u32> = sde
        .strings
        .attribute_names
        .iter()
        .map(|(&id, name)| (name.to_lowercase(), id))
        .collect();

    let resolve_type = |raw: &str| -> Option<u32> {
        let (primary, fallback) = extract_localized_name(raw);
        name_index
            .get(&primary.to_lowercase())
            .copied()
            .or_else(|| {
                fallback
                    .as_deref()
                    .and_then(|fb| name_index.get(&fb.to_lowercase()).copied())
            })
    };

    let mut fits = Vec::with_capacity(pending_fittings.len());
    let mut warnings = Vec::new();

    for pf in pending_fittings {
        let Some(ship_raw) = pf.ship_type_raw.as_deref() else {
            warnings.push(format!("Skipped fit `{}`: missing <shipType>", pf.name));
            continue;
        };
        let Some(ship_type_id) = resolve_type(ship_raw) else {
            let (clean_ship, _) = extract_localized_name(ship_raw);
            warnings.push(format!(
                "Skipped fit `{}`: unrecognized hull `{clean_ship}`",
                pf.name
            ));
            continue;
        };

        let mut fit = FitState::new(ship_type_id, &pf.name);
        if let Some(desc) = pf.description.as_deref() {
            let cleaned = clean_eve_description(desc);
            if !cleaned.is_empty() {
                fit.notes = cleaned;
            }
        }

        // Collect slotted modules with (rack_order, slot_index, module) so they end up in clean order
        let mut slotted_modules: Vec<(u8, usize, FittedModule)> = Vec::new();
        let mut active_count_by_group: HashMap<u32, u32> = HashMap::new();

        for hw in pf.hardware {
            let lookup_name = hw.base_type.as_deref().unwrap_or(&hw.type_name);
            let Some(type_id) = resolve_type(lookup_name)
                .or_else(|| resolve_type(&hw.type_name))
            else {
                let (clean_name, _) = extract_localized_name(lookup_name);
                warnings.push(format!(
                    "`{}`: unrecognized item `{clean_name}`",
                    pf.name
                ));
                continue;
            };

            let Some(rec) = sde.numeric.types.get(&type_id) else {
                continue;
            };
            let slot_lower = hw.slot_raw.trim().to_lowercase();

            if slot_lower == "cargo" {
                fit.cargo.push(CargoItem {
                    type_id,
                    quantity: hw.qty,
                });
                continue;
            }
            if slot_lower == "drone bay" || rec.category_id == categories::DRONE {
                // Imported drones always start inactive (off) matching Pyfa
                fit.drones.push(FittedDrone {
                    type_id,
                    quantity: hw.qty,
                    active_count: 0,
                });
                continue;
            }
            if slot_lower == "fighter bay" || rec.category_id == categories::FIGHTER {
                fit.fighters.push(FittedFighter {
                    type_id,
                    quantity: hw.qty,
                    active_count: hw.qty,
                });
                continue;
            }

            let resolved_slot = sde
                .slot_for_type(type_id)
                .or_else(|| slot_from_xml_attr(&slot_lower));

            let Some(slot) = resolved_slot else {
                if rec.category_id == categories::CHARGE {
                    fit.cargo.push(CargoItem {
                        type_id,
                        quantity: hw.qty,
                    });
                } else {
                    let (clean_name, _) = extract_localized_name(lookup_name);
                    warnings.push(format!(
                        "`{}`: `{clean_name}` has no recognized fitting slot",
                        pf.name
                    ));
                }
                continue;
            };

            match slot {
                SlotType::Implant => {
                    fit.implants.push(FittedAugmentation {
                        type_id,
                        active: true,
                    });
                }
                SlotType::Booster => {
                    fit.boosters.push(FittedAugmentation {
                        type_id,
                        active: true,
                    });
                }
                SlotType::Drone => {
                    fit.drones.push(FittedDrone {
                        type_id,
                        quantity: hw.qty,
                        active_count: 0,
                    });
                }
                SlotType::Cargo => {
                    fit.cargo.push(CargoItem {
                        type_id,
                        quantity: hw.qty,
                    });
                }
                SlotType::High
                | SlotType::Mid
                | SlotType::Low
                | SlotType::Rig
                | SlotType::Subsystem => {
                    let state = if sde.is_active_module(type_id) && !sde.is_cloaking_device(type_id)
                    {
                        let group_id = rec.group_id;
                        let max_active = sde.max_group_active(type_id);
                        let exceeds_limit = max_active.is_some_and(|limit| {
                            active_count_by_group.get(&group_id).copied().unwrap_or(0) >= limit
                        });
                        if exceeds_limit {
                            ModuleState::Online
                        } else {
                            *active_count_by_group.entry(group_id).or_insert(0) += 1;
                            ModuleState::Active
                        }
                    } else {
                        ModuleState::Online
                    };

                    let mutaplasmid_overrides = hw
                        .mutated_attrs
                        .as_deref()
                        .map(|raw| parse_mutated_attrs(raw, &attr_name_index))
                        .unwrap_or_default();

                    let rack_order = match slot {
                        SlotType::Low => 0,
                        SlotType::Mid => 1,
                        SlotType::High => 2,
                        SlotType::Rig => 3,
                        SlotType::Subsystem => 4,
                        _ => 5,
                    };
                    let slot_idx = parse_slot_index(&slot_lower);

                    slotted_modules.push((
                        rack_order,
                        slot_idx,
                        FittedModule {
                            type_id,
                            slot,
                            state,
                            charge_type_id: None,
                            mutaplasmid_overrides,
                            spool_factor: None,
                            rah_resists: None,
                            rah_auto_adapt: false,
                        },
                    ));
                }
            }
        }

        slotted_modules.sort_by_key(|(rack, idx, _)| (*rack, *idx));
        fit.modules = slotted_modules.into_iter().map(|(_, _, m)| m).collect();
        fits.push(fit);
    }

    if fits.is_empty() {
        return Err(XmlError::NoFittings);
    }

    Ok(XmlImportResult { fits, warnings })
}
