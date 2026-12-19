use std::collections::{BTreeMap, BTreeSet, HashMap};

use eve_dogma_core::constants::{attrs, groups};
use eve_dogma_core::sde::SdeBundle;
use serde::Serialize;

/// One differing dogma attribute between a base item (currently fitted) and a candidate variant.
#[derive(Debug, Clone, Serialize)]
pub struct VariantAttrDiffJs {
    pub attribute_id: u32,
    pub label: String,
    pub short_label: String,
    pub base_value: f64,
    pub candidate_value: f64,
    pub base_formatted: String,
    pub candidate_formatted: String,
    pub delta_formatted: String,
    /// +1 = candidate is better, -1 = candidate is worse, 0 = neutral
    pub sentiment: i8,
    /// Lower = higher display priority (1 = fitting, 2 = core output/tank/cap/prop, 3 = secondary)
    pub priority: u8,
}

/// Attributes that are pure metadata, skill requirements, or fitting-restriction IDs.
fn is_ignored_attribute(aid: u32, attr_name: &str, unit_id: Option<u32>) -> bool {
    if matches!(
        aid,
        633   // metaLevelOld
        | 422 // techLevel
        | 1692 // metaGroupID
        | 182 | 183 | 184 | 1285 | 1289 | 1290 // requiredSkill1..6
        | 277 | 278 | 279 | 1286 | 1287 | 1288 // requiredSkill1Level..6
        | 1212 // requiredThermoDynamicsSkill
        | 127 | 128 | 604 | 605 | 606 | 609 | 610 // ammoLoaded, chargeSize, chargeGroup1..5
        | 1547 // rigSize
        | 1544 // maxGroupFitted
        | 763  // maxGroupActive
        | 1380 // fitsToShipType
        | 1154 // upgradeSlotsLeft
        | 124  // mainColor
        | 161  // volume
        | 162  // radius
        | 484 | 524 | 525 // uniformity
        | 1180 // heatAbsorbtionRateModifier
        | 1224 // heatGenerationMultiplier
        | 1178 | 1179 | 1196 | 1198 | 1199 | 1200 | 1259 | 1261 | 1262 // ship heat rack attrs
        | 2468 | 2470 | 2472 | 2536 // warfareBuff1..4ID
        | 137 | 138 | 139 // misc internal flags
        | 131 | 132 | 133 | 134 | 135 | 136
        | 661 | 662 | 663 | 664 // maxSubSystems / internal
        | 1872 | 1879 | 1880 | 1881 | 1944 | 2463 | 2486 | 2487 | 2488
    ) {
        return true;
    }

    // Internal ID unit types: groupID (115), typeID (116), attributeID (119), sizeclass (117)
    if matches!(unit_id, Some(115 | 116 | 117 | 119)) {
        return true;
    }

    let lower = attr_name.to_lowercase();
    if lower.starts_with("requiredskill")
        || lower.starts_with("canfitship")
        || lower.starts_with("chargegroup")
        || lower.starts_with("rigset")
        || lower.ends_with("skilllevel")
        || lower.contains("disallow")
        || lower.starts_with("warfarebuff") && lower.ends_with("id")
        || lower.starts_with("implantness")
        || lower.starts_with("boosterness")
        || lower.starts_with("subsystemslot")
        || lower.starts_with("drawback") && lower.contains("group")
    {
        return true;
    }

    false
}

struct AttrMeta {
    label: &'static str,
    short: &'static str,
    priority: u8,
}

fn known_attr_meta(aid: u32) -> Option<AttrMeta> {
    let m = match aid {
        // Priority 1: Core performance stats (shown first in chips!)
        attrs::DAMAGE_MULTIPLIER => AttrMeta { label: "Damage Multiplier", short: "Dmg", priority: 1 },
        attrs::SPEED_MULTIPLIER => AttrMeta { label: "Rate of Fire Bonus", short: "ROF", priority: 1 },
        attrs::SPEED => AttrMeta { label: "Rate of Fire", short: "ROF", priority: 1 },
        attrs::SHIELD_BONUS => AttrMeta { label: "Shield Boost", short: "Boost", priority: 1 },
        attrs::ARMOR_DAMAGE_AMOUNT => AttrMeta { label: "Armor Repair", short: "Rep", priority: 1 },
        attrs::STRUCTURE_DAMAGE_AMOUNT => AttrMeta { label: "Hull Repair", short: "HRep", priority: 1 },
        72 => AttrMeta { label: "Shield HP", short: "Shield", priority: 1 }, // capacityBonus (Shield Extender)
        1159 => AttrMeta { label: "Armor HP", short: "Armor", priority: 1 }, // armorHPBonusAdd (Armor Plate)
        attrs::EM_DAMAGE_RESISTANCE_BONUS => AttrMeta { label: "EM Resist", short: "EM", priority: 1 },
        attrs::THERMAL_DAMAGE_RESISTANCE_BONUS => AttrMeta { label: "Thermal Resist", short: "Thm", priority: 1 },
        attrs::KINETIC_DAMAGE_RESISTANCE_BONUS => AttrMeta { label: "Kinetic Resist", short: "Kin", priority: 1 },
        attrs::EXPLOSIVE_DAMAGE_RESISTANCE_BONUS => AttrMeta { label: "Explosive Resist", short: "Exp", priority: 1 },
        attrs::CAPACITOR_BONUS => AttrMeta { label: "Cap Bonus", short: "Cap+", priority: 1 },
        2267 => AttrMeta { label: "Neut Resistance", short: "NeutRes", priority: 1 },
        attrs::POWER_TRANSFER_AMOUNT => AttrMeta { label: "Cap Transfer", short: "CapTx", priority: 1 },
        attrs::ENERGY_NEUT_AMOUNT => AttrMeta { label: "Neut Amount", short: "Neut", priority: 1 },
        attrs::SPEED_FACTOR => AttrMeta { label: "Speed Bonus", short: "Speed", priority: 1 },
        attrs::WARP_SCRAMBLE_STRENGTH => AttrMeta { label: "Scram Strength", short: "Pts", priority: 1 },
        attrs::WARP_SCRAMBLE_RANGE => AttrMeta { label: "Disrupt Range", short: "Range", priority: 1 },
        attrs::MAX_RANGE => AttrMeta { label: "Optimal Range", short: "Opt", priority: 1 },
        attrs::EMP_FIELD_RANGE => AttrMeta { label: "Smartbomb Range", short: "Range", priority: 1 },
        attrs::MINING_AMOUNT => AttrMeta { label: "Mining Yield", short: "Yield", priority: 1 },
        attrs::EM_DAMAGE => AttrMeta { label: "EM Damage", short: "EM", priority: 1 },
        attrs::THERMAL_DAMAGE => AttrMeta { label: "Thermal Damage", short: "Thm", priority: 1 },
        attrs::KINETIC_DAMAGE => AttrMeta { label: "Kinetic Damage", short: "Kin", priority: 1 },
        attrs::EXPLOSIVE_DAMAGE => AttrMeta { label: "Explosive Damage", short: "Exp", priority: 1 },
        213 => AttrMeta { label: "Missile Damage Bonus", short: "Dmg", priority: 1 },
        144 => AttrMeta { label: "Cap Recharge Bonus", short: "CapReg", priority: 1 },
        169 => AttrMeta { label: "Inertia Modifier", short: "Align", priority: 1 },

        // Priority 2: Fitting & Activation Costs + Secondary Combat Stats
        attrs::CPU => AttrMeta { label: "CPU", short: "CPU", priority: 2 },
        attrs::POWER => AttrMeta { label: "Powergrid", short: "PG", priority: 2 },
        attrs::UPGRADE_COST => AttrMeta { label: "Calibration", short: "Calib", priority: 2 },
        attrs::CAPACITOR_NEED => AttrMeta { label: "Activation Cost", short: "Cap", priority: 2 },
        attrs::DURATION => AttrMeta { label: "Cycle Time", short: "Cycle", priority: 2 },
        attrs::FALLOFF => AttrMeta { label: "Falloff", short: "Fall", priority: 2 },
        attrs::FALLOFF_EFFECTIVENESS => AttrMeta { label: "Falloff", short: "Fall", priority: 2 },
        attrs::TRACKING_SPEED => AttrMeta { label: "Tracking", short: "Track", priority: 2 },
        attrs::SIGNATURE_RADIUS_BONUS | 983 => AttrMeta { label: "Sig Radius", short: "Sig", priority: 2 },
        147 => AttrMeta { label: "Cap Capacity", short: "Cap%", priority: 2 }, // capacitorCapacityMultiplier
        attrs::MASS_ADDITION => AttrMeta { label: "Mass Added", short: "Mass", priority: 2 },
        567 => AttrMeta { label: "Thrust", short: "Thrust", priority: 2 }, // speedBoostFactor
        attrs::CAPACITY => AttrMeta { label: "Charge Capacity", short: "Cap m³", priority: 2 },
        attrs::RELOAD_TIME => AttrMeta { label: "Reload Time", short: "Reload", priority: 2 },
        attrs::CLOAKING_TARGETING_DELAY => AttrMeta { label: "Targeting Delay", short: "Delay", priority: 2 },
        attrs::DAMAGE_MULTIPLIER_BONUS_PER_CYCLE => AttrMeta { label: "Spool / Cycle", short: "Spool", priority: 2 },
        attrs::DAMAGE_MULTIPLIER_BONUS_MAX => AttrMeta { label: "Max Spool", short: "MaxSpool", priority: 2 },
        attrs::MINING_WASTE_PROBABILITY => AttrMeta { label: "Residue Prob", short: "Res%", priority: 2 },
        attrs::MINING_CRIT_CHANCE => AttrMeta { label: "Mining Crit", short: "Crit", priority: 2 },
        237 => AttrMeta { label: "Target Range Bonus", short: "LockRng", priority: 2 },
        566 => AttrMeta { label: "Scan Res Bonus", short: "ScanRes", priority: 2 },
        238 => AttrMeta { label: "Gravimetric Strength", short: "Grav", priority: 2 },
        239 => AttrMeta { label: "Ladar Strength", short: "Ladar", priority: 2 },
        240 => AttrMeta { label: "Magnetometric Strength", short: "Mag", priority: 2 },
        241 => AttrMeta { label: "Radar Strength", short: "Radar", priority: 2 },

        // Priority 3: Overheat / Heat / Misc
        attrs::HEAT_DAMAGE => AttrMeta { label: "Heat Damage", short: "Heat", priority: 3 },
        attrs::HP => AttrMeta { label: "Module HP", short: "HP", priority: 3 },
        attrs::OVERLOAD_ROF_BONUS => AttrMeta { label: "Overheat ROF", short: "OH ROF", priority: 3 },
        attrs::OVERLOAD_DAMAGE_BONUS => AttrMeta { label: "Overheat Dmg", short: "OH Dmg", priority: 3 },
        attrs::OVERLOAD_SPEED_FACTOR_BONUS => AttrMeta { label: "Overheat Speed", short: "OH Spd", priority: 3 },
        attrs::OVERLOAD_HARDENING_BONUS => AttrMeta { label: "Overheat Resist", short: "OH Res", priority: 3 },
        attrs::OVERLOAD_ARMOR_DAMAGE_AMOUNT => AttrMeta { label: "Overheat Rep", short: "OH Rep", priority: 3 },
        attrs::OVERLOAD_SHIELD_BONUS => AttrMeta { label: "Overheat Boost", short: "OH Bst", priority: 3 },
        _ => return None,
    };
    Some(m)
}

fn humanize_camel_case(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(raw.len() + 8);
    let chars: Vec<char> = raw.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if i == 0 {
            for uc in c.to_uppercase() {
                out.push(uc);
            }
        } else {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).map(|n| n.is_lowercase()).unwrap_or(false);
            if c.is_uppercase() && (prev.is_lowercase() || (prev.is_uppercase() && next_lower)) {
                out.push(' ');
            }
            out.push(c);
        }
    }
    out.replace("Cpu", "CPU")
        .replace("Hp", "HP")
        .replace("Em ", "EM ")
        .replace("Rof", "ROF")
}

fn make_short_label(label: &str) -> String {
    let words: Vec<&str> = label.split_whitespace().collect();
    if words.len() == 1 {
        return words[0].chars().take(8).collect();
    }
    if label.len() <= 10 {
        return label.to_string();
    }
    format!(
        "{} {}",
        words[0].chars().take(4).collect::<String>(),
        words[1].chars().take(4).collect::<String>()
    )
}

fn fmt_num(val: f64, decimals: usize) -> String {
    let s = format!("{val:.decimals$}");
    if s.contains('.') {
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    } else if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

fn smart_decimals(v: f64) -> usize {
    let a = v.abs();
    if a >= 100.0 {
        0
    } else if a >= 10.0 {
        1
    } else if a >= 1.0 {
        2
    } else {
        3
    }
}

fn fmt_signed(val: f64, decimals: usize, suffix: &str) -> String {
    let sign = if val > 0.0 { "+" } else { "" };
    format!("{sign}{}{suffix}", fmt_num(val, decimals))
}

#[derive(Clone, Copy)]
enum DisplayMode {
    Raw { suffix: &'static str },
    Meters,
    Kilograms,
    Milliseconds,
    Newtons,
    /// CCP negative-percentage resist bonus (e.g. -55.0 -> 55% resist; more negative = better)
    NegPercentResist,
    /// CCP resonance (0.6 -> 40% resist; lower = better)
    InverseAbsPercent,
    /// CCP multiplier where 1.0 is baseline (1.10 -> +10%, 0.895 -> -10.5%)
    ModifierPercent,
    /// CCP inversed multiplier where 1.0 is baseline (0.85 -> -15%, 1.15 -> +15%)
    InversedModifierPercent,
    /// CCP absolute fraction (0.25 -> 25%)
    AbsFractionPercent,
}

fn display_mode_for(aid: u32, unit_id: Option<u32>, base: f64, cand: f64) -> DisplayMode {
    // Explicit well-known overrides first
    match aid {
        attrs::EM_DAMAGE_RESISTANCE_BONUS
        | attrs::THERMAL_DAMAGE_RESISTANCE_BONUS
        | attrs::KINETIC_DAMAGE_RESISTANCE_BONUS
        | attrs::EXPLOSIVE_DAMAGE_RESISTANCE_BONUS => {
            if base <= 0.0 && cand <= 0.0 {
                return DisplayMode::NegPercentResist;
            }
            return DisplayMode::Raw { suffix: "%" };
        }
        attrs::SPEED_MULTIPLIER => return DisplayMode::ModifierPercent,
        attrs::DAMAGE_MULTIPLIER => return DisplayMode::Raw { suffix: "x" },
        144 | 147 | 169 => return DisplayMode::ModifierPercent, // capRecharge, capCapacityMult, agilityMult
        attrs::SIGNATURE_RADIUS_BONUS => {
            // Shield extenders use flat meters (unit 1), MWDs use % (unit 105)
            return match unit_id {
                Some(1) => DisplayMode::Meters,
                _ => DisplayMode::Raw { suffix: "%" },
            };
        }
        _ => {}
    }

    match unit_id {
        Some(1) => DisplayMode::Meters,
        Some(2) => DisplayMode::Kilograms,
        Some(3) => DisplayMode::Raw { suffix: " s" },
        Some(9) => DisplayMode::Raw { suffix: " m³" },
        Some(10) => DisplayMode::Raw { suffix: " m/s" },
        Some(101) => DisplayMode::Milliseconds,
        Some(104) => DisplayMode::Raw { suffix: "x" },
        Some(105 | 121 | 124) => DisplayMode::Raw { suffix: "%" },
        Some(106) => DisplayMode::Raw { suffix: " tf" },
        Some(107) => DisplayMode::Raw { suffix: " MW" },
        Some(108) => DisplayMode::InverseAbsPercent,
        Some(109) => DisplayMode::ModifierPercent,
        Some(111) => DisplayMode::InversedModifierPercent,
        Some(112) => DisplayMode::Raw { suffix: " rad/s" },
        Some(113) => DisplayMode::Raw { suffix: " HP" },
        Some(114) => DisplayMode::Raw { suffix: " GJ" },
        Some(125) => DisplayMode::Newtons,
        Some(127) => DisplayMode::AbsFractionPercent,
        Some(135) => DisplayMode::Raw { suffix: " AU/s" },
        _ => DisplayMode::Raw { suffix: "" },
    }
}

fn format_pair(mode: DisplayMode, base: f64, cand: f64) -> (String, String, String) {
    match mode {
        DisplayMode::Meters => {
            let max_abs = base.abs().max(cand.abs());
            if max_abs >= 1000.0 {
                let b = base / 1000.0;
                let c = cand / 1000.0;
                let d = c - b;
                let dec = smart_decimals(max_abs / 1000.0).min(2);
                (
                    format!("{} km", fmt_num(b, dec)),
                    format!("{} km", fmt_num(c, dec)),
                    fmt_signed(d, smart_decimals(d).min(2), " km"),
                )
            } else {
                let d = cand - base;
                let dec = smart_decimals(max_abs).min(1);
                (
                    format!("{} m", fmt_num(base, dec)),
                    format!("{} m", fmt_num(cand, dec)),
                    fmt_signed(d, smart_decimals(d).min(1), " m"),
                )
            }
        }
        DisplayMode::Kilograms => {
            let max_abs = base.abs().max(cand.abs());
            if max_abs >= 1_000_000.0 {
                let b = base / 1_000_000.0;
                let c = cand / 1_000_000.0;
                let d = c - b;
                (
                    format!("{} kt", fmt_num(b, 2)),
                    format!("{} kt", fmt_num(c, 2)),
                    fmt_signed(d, 2, " kt"),
                )
            } else if max_abs >= 1000.0 {
                let b = base / 1000.0;
                let c = cand / 1000.0;
                let d = c - b;
                (
                    format!("{} t", fmt_num(b, 1)),
                    format!("{} t", fmt_num(c, 1)),
                    fmt_signed(d, 1, " t"),
                )
            } else {
                let d = cand - base;
                (
                    format!("{} kg", fmt_num(base, 0)),
                    format!("{} kg", fmt_num(cand, 0)),
                    fmt_signed(d, 0, " kg"),
                )
            }
        }
        DisplayMode::Milliseconds => {
            let b = base / 1000.0;
            let c = cand / 1000.0;
            let d = c - b;
            (
                format!("{} s", fmt_num(b, 2)),
                format!("{} s", fmt_num(c, 2)),
                fmt_signed(d, 2, " s"),
            )
        }
        DisplayMode::Newtons => {
            let max_abs = base.abs().max(cand.abs());
            if max_abs >= 1_000_000.0 {
                let b = base / 1_000_000.0;
                let c = cand / 1_000_000.0;
                let d = c - b;
                (
                    format!("{} MN", fmt_num(b, 2)),
                    format!("{} MN", fmt_num(c, 2)),
                    fmt_signed(d, 2, " MN"),
                )
            } else if max_abs >= 1000.0 {
                let b = base / 1000.0;
                let c = cand / 1000.0;
                let d = c - b;
                (
                    format!("{} kN", fmt_num(b, 1)),
                    format!("{} kN", fmt_num(c, 1)),
                    fmt_signed(d, 1, " kN"),
                )
            } else {
                let d = cand - base;
                (
                    format!("{} N", fmt_num(base, 0)),
                    format!("{} N", fmt_num(cand, 0)),
                    fmt_signed(d, 0, " N"),
                )
            }
        }
        DisplayMode::NegPercentResist => {
            let b = -base;
            let c = -cand;
            let d = c - b;
            (
                format!("{}%", fmt_num(b, 1)),
                format!("{}%", fmt_num(c, 1)),
                fmt_signed(d, 1, "%"),
            )
        }
        DisplayMode::InverseAbsPercent => {
            let b = (1.0 - base) * 100.0;
            let c = (1.0 - cand) * 100.0;
            let d = c - b;
            (
                format!("{}%", fmt_num(b, 1)),
                format!("{}%", fmt_num(c, 1)),
                fmt_signed(d, 1, "%"),
            )
        }
        DisplayMode::ModifierPercent => {
            let b = (base - 1.0) * 100.0;
            let c = (cand - 1.0) * 100.0;
            let d = c - b;
            (
                fmt_signed(b, 1, "%"),
                fmt_signed(c, 1, "%"),
                fmt_signed(d, 1, "%"),
            )
        }
        DisplayMode::InversedModifierPercent => {
            let b = (1.0 - base) * 100.0;
            let c = (1.0 - cand) * 100.0;
            let d = c - b;
            (
                format!("{}%", fmt_num(b, 1)),
                format!("{}%", fmt_num(c, 1)),
                fmt_signed(d, 1, "%"),
            )
        }
        DisplayMode::AbsFractionPercent => {
            let b = base * 100.0;
            let c = cand * 100.0;
            let d = c - b;
            (
                format!("{}%", fmt_num(b, 1)),
                format!("{}%", fmt_num(c, 1)),
                fmt_signed(d, 1, "%"),
            )
        }
        DisplayMode::Raw { suffix } => {
            let d = cand - base;
            let dec = smart_decimals(base.abs().max(cand.abs()));
            let d_dec = smart_decimals(d);
            (
                format!("{}{suffix}", fmt_num(base, dec)),
                format!("{}{suffix}", fmt_num(cand, dec)),
                fmt_signed(d, d_dec, suffix),
            )
        }
    }
}

fn compute_sentiment(
    sde: &SdeBundle,
    group_id: u32,
    has_throughput: bool,
    aid: u32,
    base: f64,
    cand: f64,
) -> i8 {
    let diff = cand - base;
    if diff.abs() <= 1e-9 {
        return 0;
    }

    // Stasis webs & grapplers have negative speedFactor (e.g. -60% -> -62% is BETTER)
    if aid == attrs::SPEED_FACTOR
        && matches!(group_id, groups::STASIS_WEB | groups::STASIS_GRAPPLER)
    {
        return if diff < 0.0 { 1 } else { -1 };
    }

    // Cycle time is shorter=better on throughput modules (reps, boosters, neuts, smartbombs, miners)
    // but neutral on hardeners/props/EWAR where longer cycle saves cap & heat per second.
    if aid == attrs::DURATION {
        return if has_throughput {
            if diff < 0.0 { 1 } else { -1 }
        } else {
            0
        };
    }

    // Explicit EVE overrides where CCP high_is_good is sometimes inconsistent or subtle
    let high_is_good = match aid {
        attrs::CPU
        | attrs::POWER
        | attrs::UPGRADE_COST
        | attrs::CAPACITOR_NEED
        | attrs::SPEED
        | attrs::SPEED_MULTIPLIER
        | attrs::SIGNATURE_RADIUS_BONUS
        | 983 // signatureRadiusAdd
        | attrs::MASS_ADDITION
        | attrs::RELOAD_TIME
        | attrs::CLOAKING_TARGETING_DELAY
        | attrs::HEAT_DAMAGE
        | attrs::MINING_WASTE_PROBABILITY
        | attrs::EM_DAMAGE_RESISTANCE_BONUS
        | attrs::THERMAL_DAMAGE_RESISTANCE_BONUS
        | attrs::KINETIC_DAMAGE_RESISTANCE_BONUS
        | attrs::EXPLOSIVE_DAMAGE_RESISTANCE_BONUS
        | 144 // capacitorRechargeRateMultiplier (lower = faster recharge)
        | 169 // agilityMultiplier (lower = faster align)
        => false,
        attrs::DAMAGE_MULTIPLIER
        | attrs::SHIELD_BONUS
        | attrs::ARMOR_DAMAGE_AMOUNT
        | attrs::STRUCTURE_DAMAGE_AMOUNT
        | 72   // capacityBonus (Shield HP)
        | 1159 // armorHPBonusAdd (Armor HP)
        | attrs::CAPACITOR_BONUS
        | 147  // capacitorCapacityMultiplier (higher = less cap penalty on MWD!)
        | attrs::MAX_RANGE
        | attrs::FALLOFF
        | attrs::FALLOFF_EFFECTIVENESS
        | attrs::TRACKING_SPEED
        | attrs::CAPACITY
        | attrs::WARP_SCRAMBLE_STRENGTH
        | attrs::WARP_SCRAMBLE_RANGE
        | attrs::MINING_AMOUNT
        | attrs::POWER_TRANSFER_AMOUNT
        | attrs::ENERGY_NEUT_AMOUNT
        | 2267 // energyWarfareResistance (higher = more neut resist? wait: check SDE!)
        => {
            if aid == 2267 {
                // energyWarfareResistance is resonance (0.75 = 25% resist), so LOWER is better!
                false
            } else {
                true
            }
        }
        _ => sde
            .numeric
            .dogma_attributes
            .get(&aid)
            .map(|a| a.high_is_good)
            .unwrap_or(true),
    };

    if high_is_good {
        if diff > 0.0 { 1 } else { -1 }
    } else if diff < 0.0 {
        1
    } else {
        -1
    }
}

/// Compare base dogma attributes of `base_type_id` (current) against `candidate_type_id` (variant).
pub fn compute_variant_diffs(
    sde: &SdeBundle,
    base_type_id: u32,
    candidate_type_id: u32,
) -> Vec<VariantAttrDiffJs> {
    if base_type_id == candidate_type_id {
        return Vec::new();
    }

    let group_id = sde
        .numeric
        .types
        .get(&candidate_type_id)
        .or_else(|| sde.numeric.types.get(&base_type_id))
        .map(|t| t.group_id)
        .unwrap_or(0);

    let mut base_map: HashMap<u32, f64> = HashMap::new();
    let mut cand_map: HashMap<u32, f64> = HashMap::new();
    let mut all_ids: BTreeSet<u32> = BTreeSet::new();

    if let Some(td) = sde.numeric.type_dogma.get(&base_type_id) {
        for &(aid, val) in &td.attributes {
            base_map.insert(aid, val);
            all_ids.insert(aid);
        }
    }
    if let Some(td) = sde.numeric.type_dogma.get(&candidate_type_id) {
        for &(aid, val) in &td.attributes {
            cand_map.insert(aid, val);
            all_ids.insert(aid);
        }
    }

    let has_throughput = [
        attrs::SHIELD_BONUS,
        attrs::ARMOR_DAMAGE_AMOUNT,
        attrs::STRUCTURE_DAMAGE_AMOUNT,
        attrs::POWER_TRANSFER_AMOUNT,
        attrs::ENERGY_NEUT_AMOUNT,
        attrs::MINING_AMOUNT,
        attrs::EM_DAMAGE,
        attrs::THERMAL_DAMAGE,
        attrs::KINETIC_DAMAGE,
        attrs::EXPLOSIVE_DAMAGE,
    ]
    .iter()
    .any(|aid| base_map.get(aid).copied().unwrap_or(0.0) > 0.0 || cand_map.get(aid).copied().unwrap_or(0.0) > 0.0);

    // Collect raw differing attributes
    let mut raw_diffs: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    for aid in all_ids {
        let attr_rec = sde.numeric.dogma_attributes.get(&aid);
        let unit_id = attr_rec.and_then(|a| a.unit_id);
        let raw_name = sde
            .strings
            .attribute_names
            .get(&aid)
            .map(|s| s.as_str())
            .unwrap_or("");
        if is_ignored_attribute(aid, raw_name, unit_id) {
            continue;
        }
        let default_val = attr_rec.map(|a| a.default_value).unwrap_or(0.0);
        let b_val = base_map.get(&aid).copied().unwrap_or(default_val);
        let c_val = cand_map.get(&aid).copied().unwrap_or(default_val);
        if (c_val - b_val).abs() <= 1e-6 {
            continue;
        }
        raw_diffs.insert(aid, (b_val, c_val));
    }

    let mut out: Vec<VariantAttrDiffJs> = Vec::new();
    let mut collapsed: BTreeSet<u32> = BTreeSet::new();

    // Collapse identical 4-resist quads into a single crisp row
    let resist_quads: &[([u32; 4], &str, &str)] = &[
        (
            [
                attrs::EM_DAMAGE_RESISTANCE_BONUS,
                attrs::THERMAL_DAMAGE_RESISTANCE_BONUS,
                attrs::KINETIC_DAMAGE_RESISTANCE_BONUS,
                attrs::EXPLOSIVE_DAMAGE_RESISTANCE_BONUS,
            ],
            "All Resists",
            "Res",
        ),
        ([974, 975, 976, 977], "Hull Resists", "HullRes"),
        ([980, 981, 982, 983], "Armor Resists", "ArmRes"),
        ([978, 979, 980, 981], "Shield Resists", "ShdRes"),
        ([267, 268, 269, 270], "Armor Resists", "ArmRes"),
        ([271, 272, 273, 274], "Shield Resists", "ShdRes"),
        ([109, 110, 111, 113], "Hull Resists", "HullRes"),
        ([114, 116, 117, 118], "All Damage", "Dmg"),
    ];

    for &(quad, label, short) in resist_quads {
        if quad.iter().any(|id| collapsed.contains(id)) {
            continue;
        }
        if let Some(&(b0, c0)) = raw_diffs.get(&quad[0]) {
            let all_match = quad[1..].iter().all(|id| {
                raw_diffs
                    .get(id)
                    .map(|&(b, c)| (b - b0).abs() <= 1e-6 && (c - c0).abs() <= 1e-6)
                    .unwrap_or(false)
            });
            if all_match {
                let unit_id = sde
                    .numeric
                    .dogma_attributes
                    .get(&quad[0])
                    .and_then(|a| a.unit_id);
                let mode = display_mode_for(quad[0], unit_id, b0, c0);
                let (bf, cf, df) = format_pair(mode, b0, c0);
                let sentiment = compute_sentiment(sde, group_id, has_throughput, quad[0], b0, c0);
                out.push(VariantAttrDiffJs {
                    attribute_id: quad[0],
                    label: label.to_string(),
                    short_label: short.to_string(),
                    base_value: b0,
                    candidate_value: c0,
                    base_formatted: bf,
                    candidate_formatted: cf,
                    delta_formatted: df,
                    sentiment,
                    priority: 1,
                });
                for id in quad {
                    collapsed.insert(id);
                }
            }
        }
    }

    for (aid, (b_val, c_val)) in raw_diffs {
        if collapsed.contains(&aid) {
            continue;
        }
        let attr_rec = sde.numeric.dogma_attributes.get(&aid);
        let unit_id = attr_rec.and_then(|a| a.unit_id);
        let (label, short_label, priority) = if let Some(m) = known_attr_meta(aid) {
            (m.label.to_string(), m.short.to_string(), m.priority)
        } else {
            let raw_name = sde
                .strings
                .attribute_names
                .get(&aid)
                .map(|s| s.as_str())
                .unwrap_or("");
            let pretty = if raw_name.is_empty() {
                format!("Attr #{aid}")
            } else {
                humanize_camel_case(raw_name)
            };
            let short = make_short_label(&pretty);
            (pretty, short, 3)
        };

        let mode = display_mode_for(aid, unit_id, b_val, c_val);
        let (bf, cf, df) = format_pair(mode, b_val, c_val);
        let sentiment = compute_sentiment(sde, group_id, has_throughput, aid, b_val, c_val);

        out.push(VariantAttrDiffJs {
            attribute_id: aid,
            label,
            short_label,
            base_value: b_val,
            candidate_value: c_val,
            base_formatted: bf,
            candidate_formatted: cf,
            delta_formatted: df,
            sentiment,
            priority,
        });
    }

    // Sort: priority ascending, then known fitting order (CPU before PG before Cap), then label
    out.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| attr_tiebreak(a.attribute_id).cmp(&attr_tiebreak(b.attribute_id)))
            .then_with(|| a.label.cmp(&b.label))
    });

    out
}

fn attr_tiebreak(aid: u32) -> u16 {
    match aid {
        attrs::CPU => 10,
        attrs::POWER => 11,
        attrs::UPGRADE_COST => 12,
        attrs::CAPACITOR_NEED => 13,
        attrs::DURATION => 14,
        _ => 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn real_sde_variant_diffs_sanity_check() {
        let sde_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../web-ui/public/sde/sde-3857798.bin.zst");
        if !sde_path.exists() {
            return;
        }
        let bytes = std::fs::read(&sde_path).expect("read sde");
        let sde = SdeBundle::from_zstd_bytes(&bytes).expect("decode sde");

        let find = |name: &str| -> u32 {
            sde.strings
                .type_names
                .iter()
                .find(|(_, n)| n.as_str() == name)
                .map(|(&id, _)| id)
                .unwrap_or_else(|| panic!("type not found: {name}"))
        };

        // 1. Large Shield Extender II vs Republic Fleet Large Shield Extender
        let lse2 = find("Large Shield Extender II");
        let rf_lse = find("Republic Fleet Large Shield Extender");
        let lse_diffs = compute_variant_diffs(&sde, lse2, rf_lse);
        assert!(lse_diffs.iter().any(|d| d.attribute_id == attrs::CPU && d.sentiment == 1));
        assert!(lse_diffs.iter().any(|d| d.attribute_id == attrs::POWER && d.sentiment == 1));
        assert!(lse_diffs.iter().any(|d| d.attribute_id == 72 && d.sentiment == 1));

        // 2. Multispectrum Shield Hardener II vs Pithum C-Type Multispectrum Shield Hardener
        let msh2 = find("Multispectrum Shield Hardener II");
        let c_msh = find("Pithum C-Type Multispectrum Shield Hardener");
        let msh_diffs = compute_variant_diffs(&sde, msh2, c_msh);
        assert!(
            msh_diffs.iter().any(|d| d.label == "All Resists" && d.sentiment == 1),
            "expected collapsed All Resists with positive sentiment, got: {msh_diffs:#?}"
        );

        // 3. 50MN Microwarpdrive II vs 50MN Y-T8 Compact Microwarpdrive
        let mwd2 = find("50MN Microwarpdrive II");
        let mwd_c = find("50MN Y-T8 Compact Microwarpdrive");
        let mwd_diffs = compute_variant_diffs(&sde, mwd2, mwd_c);
        assert!(mwd_diffs.iter().any(|d| d.attribute_id == attrs::POWER && d.sentiment == 1));
        assert!(mwd_diffs.iter().any(|d| d.attribute_id == attrs::CPU && d.sentiment == 1));

        // 4. Gyrostabilizer II vs Republic Fleet Gyrostabilizer
        let gyro2 = find("Gyrostabilizer II");
        let rf_gyro = find("Republic Fleet Gyrostabilizer");
        let gyro_diffs = compute_variant_diffs(&sde, gyro2, rf_gyro);
        assert!(gyro_diffs.iter().any(|d| d.attribute_id == attrs::CPU && d.sentiment == 1));

        // 5. Damage Control II vs Shadow Serpentis Damage Control
        let dcu2 = find("Damage Control II");
        let ss_dcu = find("Shadow Serpentis Damage Control");
        let dcu_diffs = compute_variant_diffs(&sde, dcu2, ss_dcu);
        assert!(dcu_diffs.iter().any(|d| d.label == "Armor Resists" && d.sentiment == 1));
        assert!(dcu_diffs.iter().any(|d| d.label == "Hull Resists" && d.sentiment == 1));
        assert!(dcu_diffs.iter().any(|d| d.label == "Shield Resists" && d.sentiment == 1));
        assert!(lse_diffs.iter().any(|d| d.label == "Sig Radius" && d.sentiment == 1));
        for list in [&lse_diffs, &msh_diffs, &mwd_diffs, &gyro_diffs, &dcu_diffs] {
            assert!(
                !list.iter().any(|d| d.label.to_lowercase().contains("rig set")),
                "hidden rigSet marker leaked into diffs: {list:#?}"
            );
        }
    }
}
