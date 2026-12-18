//! EVE DNA compact fitting format (`hull_id:mod_id;qty:charge_id;qty::`).

use eve_dogma_core::{
    constants::categories, CargoItem, FitState, FittedDrone, FittedModule, ModuleState, SdeBundle,
    SlotType,
};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DnaError {
    #[error("invalid EVE DNA string: {0}")]
    InvalidFormat(String),
}

/// Export a `FitState` into canonical EVE DNA format (`hull:sub:hi:mid:low:rig:drone:charge::`).
pub fn export_dna(fit: &FitState) -> String {
    let mut parts = vec![fit.ship_type_id.to_string()];

    let rack_order = [
        SlotType::Subsystem,
        SlotType::High,
        SlotType::Mid,
        SlotType::Low,
        SlotType::Rig,
    ];
    for slot in rack_order {
        let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
        for m in fit.modules.iter().filter(|m| m.slot == slot) {
            *counts.entry(m.type_id).or_default() += 1;
        }
        for (tid, qty) in counts {
            parts.push(format!("{tid};{qty}"));
        }
    }

    let mut drone_counts: BTreeMap<u32, u32> = BTreeMap::new();
    for d in &fit.drones {
        *drone_counts.entry(d.type_id).or_default() += d.quantity;
    }
    for (tid, qty) in drone_counts {
        parts.push(format!("{tid};{qty}"));
    }

    let mut charge_counts: BTreeMap<u32, u32> = BTreeMap::new();
    for m in &fit.modules {
        if let Some(cid) = m.charge_type_id {
            *charge_counts.entry(cid).or_default() += 1;
        }
    }
    for c in &fit.cargo {
        *charge_counts.entry(c.type_id).or_default() += c.quantity;
    }
    for (tid, qty) in charge_counts {
        parts.push(format!("{tid};{qty}"));
    }

    format!("{}::", parts.join(":"))
}

/// Parse an EVE DNA string (with or without `<url=fitting:...>` wrapper) into `FitState`.
pub fn parse_dna(input: &str, sde: &SdeBundle) -> Result<FitState, DnaError> {
    let trimmed = input.trim();
    let core = if let Some(start) = trimmed.find("fitting:") {
        let rest = &trimmed[start + "fitting:".len()..];
        rest.split('>').next().unwrap_or(rest)
    } else {
        trimmed
    };
    let core = core.trim_end_matches(':');
    let mut segs = core.split(':');
    let ship_type_id: u32 = segs
        .next()
        .ok_or_else(|| DnaError::InvalidFormat("empty DNA string".into()))?
        .parse()
        .map_err(|_| DnaError::InvalidFormat("invalid hull type_id".into()))?;

    let hull_name = sde.type_name(ship_type_id);
    let mut fit = FitState::new(ship_type_id, format!("{hull_name} (DNA)"));
    let mut charges: Vec<u32> = Vec::new();

    for seg in segs {
        if seg.is_empty() {
            continue;
        }
        let (tid_str, qty_str) = seg
            .split_once(';')
            .ok_or_else(|| DnaError::InvalidFormat(format!("expected type;qty in `{seg}`")))?;
        let tid: u32 = tid_str
            .parse()
            .map_err(|_| DnaError::InvalidFormat(format!("invalid type_id `{tid_str}`")))?;
        let qty: u32 = qty_str
            .parse()
            .map_err(|_| DnaError::InvalidFormat(format!("invalid qty `{qty_str}`")))?;

        let Some(rec) = sde.numeric.types.get(&tid) else {
            // Keep unknown modules as High slot so graceful degradation flags them
            for _ in 0..qty {
                fit.modules.push(FittedModule {
                    type_id: tid,
                    slot: SlotType::High,
                    state: ModuleState::Online,
                    charge_type_id: None,
                    mutaplasmid_overrides: Default::default(),
                    spool_factor: None,
                    rah_resists: None,
                    rah_auto_adapt: false,
                });
            }
            continue;
        };

        if rec.category_id == categories::DRONE || rec.category_id == categories::FIGHTER {
            fit.drones.push(FittedDrone {
                type_id: tid,
                quantity: qty,
                active_count: qty.min(5),
            });
        } else if rec.category_id == categories::CHARGE {
            charges.push(tid);
            fit.cargo.push(CargoItem {
                type_id: tid,
                quantity: qty,
            });
        } else if let Some(slot) = sde.slot_for_type(tid) {
            let max_active = sde.max_group_active(tid);
            let is_active_type = sde.is_active_module(tid) && !sde.is_cloaking_device(tid);
            for _ in 0..qty {
                let state = if is_active_type {
                    let exceeds_active_limit = max_active.is_some_and(|limit| {
                        let already_active = fit
                            .modules
                            .iter()
                            .filter(|m| {
                                m.state.is_active_or_higher()
                                    && sde
                                        .numeric
                                        .types
                                        .get(&m.type_id)
                                        .map(|t| t.group_id == rec.group_id)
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
                    type_id: tid,
                    slot,
                    state,
                    charge_type_id: None,
                    mutaplasmid_overrides: Default::default(),
                    spool_factor: None,
                    rah_resists: None,
                    rah_auto_adapt: false,
                });
            }
        }
    }

    // Auto-load compatible charges onto fitted modules
    for cid in charges {
        for m in &mut fit.modules {
            if m.charge_type_id.is_none() && sde.compatible_charges(m.type_id).contains(&cid) {
                m.charge_type_id = Some(cid);
            }
        }
    }

    Ok(fit)
}
