//! EFT (EVE Fitting Tool / Pyfa / EVE Client) text format parser and serializer.

use eve_dogma_core::{
    constants::categories, CargoItem, FitState, FittedAugmentation, FittedDrone, FittedFighter,
    FittedModule, ModuleState, SdeBundle, SlotType,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EftError {
    #[error("missing EFT header line `[Ship Hull, Fit Name]`")]
    MissingHeader,
    #[error("unknown ship hull `{0}` in active SDE")]
    UnknownHull(String),
}

/// Parse an EFT fit block into a `FitState` (resolving names against the active SDE).
/// Unknown module lines are collected in the returned warnings vector rather than aborting.
pub fn parse_eft(input: &str, sde: &SdeBundle) -> Result<(FitState, Vec<String>), EftError> {
    let name_index = sde.build_name_index();
    let mut lines = input.lines().map(str::trim).peekable();

    // Skip leading blank lines
    while let Some(&l) = lines.peek() {
        if l.is_empty() {
            lines.next();
        } else {
            break;
        }
    }

    let header = lines.next().ok_or(EftError::MissingHeader)?;
    if !header.starts_with('[') || !header.ends_with(']') {
        return Err(EftError::MissingHeader);
    }
    let inner = &header[1..header.len() - 1];
    let (hull_name, fit_name) = match inner.split_once(',') {
        Some((h, n)) => (h.trim(), n.trim()),
        None => (inner.trim(), "Imported Fit"),
    };

    let ship_type_id = *name_index
        .get(&hull_name.to_lowercase())
        .ok_or_else(|| EftError::UnknownHull(hull_name.to_string()))?;

    let mut fit = FitState::new(ship_type_id, fit_name);
    let mut warnings = Vec::new();

    for raw_line in lines {
        if raw_line.is_empty() {
            continue;
        }
        // Ignore empty slot placeholders like `[Empty High slot]`
        if raw_line.starts_with('[') && raw_line.ends_with(']') {
            continue;
        }

        // Check for `/offline` suffix
        let (line, forced_offline) = if let Some(stripped) = raw_line.strip_suffix("/offline") {
            (stripped.trim(), true)
        } else {
            (raw_line, false)
        };

        // Check for quantity suffix (`Item Name x5`) -> Drones or Cargo
        if let Some((item_part, qty)) = split_quantity_suffix(line) {
            if let Some(&tid) = name_index.get(&item_part.to_lowercase()) {
                let rec = &sde.numeric.types[&tid];
                if rec.category_id == categories::DRONE {
                    fit.drones.push(FittedDrone {
                        type_id: tid,
                        quantity: qty,
                        active_count: qty.min(5),
                    });
                } else if rec.category_id == categories::FIGHTER {
                    fit.fighters.push(FittedFighter {
                        type_id: tid,
                        quantity: qty,
                        active_count: qty,
                    });
                } else {
                    fit.cargo.push(CargoItem {
                        type_id: tid,
                        quantity: qty,
                    });
                }
            } else {
                warnings.push(format!("Unrecognized stacked item: {line}"));
            }
            continue;
        }

        // Check for `Module, Charge` pair
        let (mod_name, charge_name) = match line.split_once(',') {
            Some((m, c)) => (m.trim(), Some(c.trim())),
            None => (line, None),
        };

        let Some(&type_id) = name_index.get(&mod_name.to_lowercase()) else {
            warnings.push(format!("Unrecognized item: {mod_name}"));
            continue;
        };

        let Some(slot) = sde.slot_for_type(type_id) else {
            warnings.push(format!("Item `{mod_name}` has no recognized fitting slot"));
            continue;
        };

        match slot {
            SlotType::Implant => {
                fit.implants.push(FittedAugmentation {
                    type_id,
                    active: !forced_offline,
                });
            }
            SlotType::Booster => {
                fit.boosters.push(FittedAugmentation {
                    type_id,
                    active: !forced_offline,
                });
            }
            SlotType::Drone => {
                fit.drones.push(FittedDrone {
                    type_id,
                    quantity: 1,
                    active_count: 1,
                });
            }
            SlotType::High | SlotType::Mid | SlotType::Low | SlotType::Rig | SlotType::Subsystem => {
                let charge_type_id = charge_name.and_then(|cn| {
                    let found = name_index.get(&cn.to_lowercase()).copied();
                    if found.is_none() {
                        warnings.push(format!("Unrecognized charge `{cn}` for `{mod_name}`"));
                    }
                    found
                });
                let state = if forced_offline {
                    ModuleState::Offline
                } else if sde.is_active_module(type_id) && !sde.is_cloaking_device(type_id) {
                    let group_id = sde
                        .numeric
                        .types
                        .get(&type_id)
                        .map(|t| t.group_id)
                        .unwrap_or(0);
                    let exceeds_active_limit = sde.max_group_active(type_id).is_some_and(|limit| {
                        let already_active = fit
                            .modules
                            .iter()
                            .filter(|m| {
                                m.state.is_active_or_higher()
                                    && sde
                                        .numeric
                                        .types
                                        .get(&m.type_id)
                                        .map(|t| t.group_id == group_id)
                                        .unwrap_or(false)
                            })
                            .count() as u32;
                        already_active >= limit
                    });
                    if exceeds_active_limit {
                        ModuleState::Online
                    } else {
                        ModuleState::Active
                    }
                } else {
                    ModuleState::Online
                };
                fit.modules.push(FittedModule {
                    type_id,
                    slot,
                    state,
                    charge_type_id,
                    mutaplasmid_overrides: Default::default(),
                    spool_factor: None,
                    rah_resists: None,
                    rah_auto_adapt: false,
                });
            }
            SlotType::Cargo => {
                fit.cargo.push(CargoItem {
                    type_id,
                    quantity: 1,
                });
            }
        }
    }

    Ok((fit, warnings))
}

/// Serialize a `FitState` into canonical EFT text format (Low, Mid, High, Rig, Subsystem, Drones, Implants/Boosters, Cargo).
pub fn export_eft(fit: &FitState, sde: &SdeBundle) -> String {
    let mut out = String::new();
    let hull_name = sde.type_name(fit.ship_type_id);
    out.push_str(&format!("[{}, {}]\n\n", hull_name, fit.name));

    let write_rack = |out: &mut String, slot: SlotType| {
        let mut wrote_any = false;
        for m in fit.modules.iter().filter(|m| m.slot == slot) {
            let name = sde.type_name(m.type_id);
            let mut line = if let Some(cid) = m.charge_type_id {
                format!("{name}, {}", sde.type_name(cid))
            } else {
                name
            };
            if m.state == ModuleState::Offline {
                line.push_str(" /offline");
            }
            out.push_str(&line);
            out.push('\n');
            wrote_any = true;
        }
        if wrote_any {
            out.push('\n');
        }
    };

    write_rack(&mut out, SlotType::Low);
    write_rack(&mut out, SlotType::Mid);
    write_rack(&mut out, SlotType::High);
    write_rack(&mut out, SlotType::Rig);
    write_rack(&mut out, SlotType::Subsystem);

    if !fit.drones.is_empty() || !fit.fighters.is_empty() {
        for d in &fit.drones {
            out.push_str(&format!("{} x{}\n", sde.type_name(d.type_id), d.quantity));
        }
        for f in &fit.fighters {
            out.push_str(&format!("{} x{}\n", sde.type_name(f.type_id), f.quantity));
        }
        out.push('\n');
    }

    if !fit.implants.is_empty() || !fit.boosters.is_empty() {
        for imp in &fit.implants {
            out.push_str(&format!("{}\n", sde.type_name(imp.type_id)));
        }
        for bst in &fit.boosters {
            out.push_str(&format!("{}\n", sde.type_name(bst.type_id)));
        }
        out.push('\n');
    }

    if !fit.cargo.is_empty() {
        for c in &fit.cargo {
            out.push_str(&format!("{} x{}\n", sde.type_name(c.type_id), c.quantity));
        }
    }

    out.trim_end().to_string() + "\n"
}

fn split_quantity_suffix(line: &str) -> Option<(&str, u32)> {
    let idx = line.rfind(" x")?;
    let qty_str = &line[idx + 2..];
    if qty_str.is_empty() || !qty_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let qty = qty_str.parse::<u32>().ok()?;
    Some((line[..idx].trim(), qty))
}
