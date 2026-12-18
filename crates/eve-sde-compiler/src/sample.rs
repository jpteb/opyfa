//! Built-in realistic EVE Online sample SDE generator (two versioned builds for testing
//! core fitting math, SDE version switching, missing-type graceful degradation, and
//! cross-version stat diffing).

use eve_dogma_core::constants::{attrs, categories, effects, groups};
use eve_dogma_core::{
    CategoryRecord, DogmaAttributeRecord, DogmaEffectRecord, GroupRecord, MarketGroupRecord,
    ModifierDomain, ModifierFunc, ModifierInfo, ModifierOp, SdeBundle, SdeNumericData, SdeStrings,
    TypeDogma, TypeRecord, SDE_BUNDLE_FORMAT_VERSION,
};

struct Builder {
    numeric: SdeNumericData,
    strings: SdeStrings,
}

impl Builder {
    fn new() -> Self {
        Self {
            numeric: SdeNumericData::default(),
            strings: SdeStrings::default(),
        }
    }

    fn add_category(&mut self, id: u32, name: &str) {
        self.numeric.categories.insert(
            id,
            CategoryRecord {
                category_id: id,
                published: true,
            },
        );
        self.strings.category_names.insert(id, name.to_string());
    }

    fn add_group(&mut self, id: u32, category_id: u32, name: &str) {
        self.numeric.groups.insert(
            id,
            GroupRecord {
                group_id: id,
                category_id,
                published: true,
            },
        );
        self.strings.group_names.insert(id, name.to_string());
    }

    fn add_market_group(&mut self, id: u32, parent: Option<u32>, has_types: bool, name: &str) {
        self.numeric.market_groups.insert(
            id,
            MarketGroupRecord {
                market_group_id: id,
                parent_group_id: parent,
                has_types,
            },
        );
        self.strings
            .market_group_names
            .insert(id, name.to_string());
    }

    fn add_attr(&mut self, id: u32, name: &str, default: f64, high_is_good: bool, stackable: bool) {
        self.numeric.dogma_attributes.insert(
            id,
            DogmaAttributeRecord {
                attribute_id: id,
                default_value: default,
                high_is_good,
                stackable,
                unit_id: None,
            },
        );
        self.strings.attribute_names.insert(id, name.to_string());
    }

    fn add_effect(&mut self, effect_id: u32, effect_category: u32, modifiers: Vec<ModifierInfo>) {
        self.numeric.dogma_effects.insert(
            effect_id,
            DogmaEffectRecord {
                effect_id,
                effect_category,
                is_assistance: false,
                is_offensive: false,
                discharge_attribute_id: None,
                duration_attribute_id: None,
                range_attribute_id: None,
                falloff_attribute_id: None,
                tracking_speed_attribute_id: None,
                modifiers,
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn add_type(
        &mut self,
        type_id: u32,
        name: &str,
        group_id: u32,
        category_id: u32,
        market_group_id: Option<u32>,
        mass: f64,
        volume: f64,
        capacity: f64,
        radius: f64,
        meta_group_id: Option<u32>,
        variation_parent_type_id: Option<u32>,
        attributes: Vec<(u32, f64)>,
        effect_ids: Vec<u32>,
    ) {
        self.numeric.types.insert(
            type_id,
            TypeRecord {
                type_id,
                group_id,
                category_id,
                market_group_id,
                mass,
                volume,
                capacity,
                radius,
                meta_group_id,
                variation_parent_type_id,
                published: true,
            },
        );
        self.strings.type_names.insert(type_id, name.to_string());
        self.numeric.type_dogma.insert(
            type_id,
            TypeDogma {
                attributes,
                effects: effect_ids.into_iter().map(|e| (e, false)).collect(),
            },
        );
    }
}

fn m_ship(modified: u32, modifying: u32, op: ModifierOp) -> ModifierInfo {
    ModifierInfo {
        domain: ModifierDomain::Ship,
        func: ModifierFunc::ItemModifier,
        modified_attribute_id: modified,
        modifying_attribute_id: modifying,
        operation: op,
        group_id: None,
        skill_type_id: None,
    }
}

fn m_item(modified: u32, modifying: u32, op: ModifierOp) -> ModifierInfo {
    ModifierInfo {
        domain: ModifierDomain::Item,
        func: ModifierFunc::ItemModifier,
        modified_attribute_id: modified,
        modifying_attribute_id: modifying,
        operation: op,
        group_id: None,
        skill_type_id: None,
    }
}

fn m_char(modified: u32, modifying: u32, op: ModifierOp) -> ModifierInfo {
    ModifierInfo {
        domain: ModifierDomain::Char,
        func: ModifierFunc::ItemModifier,
        modified_attribute_id: modified,
        modifying_attribute_id: modifying,
        operation: op,
        group_id: None,
        skill_type_id: None,
    }
}

fn m_loc_group(group_id: u32, modified: u32, modifying: u32, op: ModifierOp) -> ModifierInfo {
    ModifierInfo {
        domain: ModifierDomain::Ship,
        func: ModifierFunc::LocationGroupModifier,
        modified_attribute_id: modified,
        modifying_attribute_id: modifying,
        operation: op,
        group_id: Some(group_id),
        skill_type_id: None,
    }
}

fn m_owner_skill(skill_id: u32, modified: u32, modifying: u32, op: ModifierOp) -> ModifierInfo {
    ModifierInfo {
        domain: ModifierDomain::Char,
        func: ModifierFunc::OwnerRequiredSkillModifier,
        modified_attribute_id: modified,
        modifying_attribute_id: modifying,
        operation: op,
        group_id: None,
        skill_type_id: Some(skill_id),
    }
}

fn m_loc_skill(skill_id: u32, modified: u32, modifying: u32, op: ModifierOp) -> ModifierInfo {
    ModifierInfo {
        domain: ModifierDomain::Ship,
        func: ModifierFunc::LocationRequiredSkillModifier,
        modified_attribute_id: modified,
        modifying_attribute_id: modifying,
        operation: op,
        group_id: None,
        skill_type_id: Some(skill_id),
    }
}

// Custom bonus attributes used by sample modules/skills (matching real CCP attr IDs)
const ATTR_SPEED_BOOST_FACTOR: u32 = 567;
const ATTR_ARMOR_HP_BONUS: u32 = 1159;
const ATTR_ARMOR_HP_BONUS_PERCENT: u32 = 335;
const ATTR_SHIELD_CAPACITY_BONUS: u32 = 72;
const ATTR_SHIELD_CAPACITY_BONUS_PCT: u32 = 337;
const ATTR_DAMAGE_MULT_BONUS_PCT: u32 = 213;
const ATTR_ROF_BONUS_PCT: u32 = 204;
const ATTR_DRONE_DMG_BONUS_PCT: u32 = 1255;
const ATTR_CPU_OUTPUT_BONUS_PCT: u32 = 424;
const ATTR_POWER_OUTPUT_BONUS_PCT: u32 = 313;
const ATTR_CAP_CAPACITY_BONUS_PCT: u32 = 314;
const ATTR_CAP_RECHARGE_BONUS_PCT: u32 = 315;
const ATTR_AGILITY_BONUS_PCT: u32 = 151;
const ATTR_VELOCITY_BONUS_PCT: u32 = 316;
const ATTR_HULL_HP_BONUS_PCT: u32 = 327;
const ATTR_SHIELD_EM_RES_BONUS: u32 = 984;
const ATTR_SHIELD_EXP_RES_BONUS: u32 = 985;
const ATTR_SHIELD_KIN_RES_BONUS: u32 = 986;
const ATTR_SHIELD_THM_RES_BONUS: u32 = 987;
const ATTR_ARMOR_EM_RES_BONUS: u32 = 988;
const ATTR_ARMOR_EXP_RES_BONUS: u32 = 989;
const ATTR_ARMOR_KIN_RES_BONUS: u32 = 990;
const ATTR_ARMOR_THM_RES_BONUS: u32 = 991;
const ATTR_HULL_EM_RES_BONUS: u32 = 974;
const ATTR_HULL_EXP_RES_BONUS: u32 = 975;
const ATTR_HULL_KIN_RES_BONUS: u32 = 976;
const ATTR_HULL_THM_RES_BONUS: u32 = 977;
const ATTR_SHIELD_BOOST_BONUS_PCT: u32 = 851;
const ATTR_ARMOR_REP_BONUS_PCT: u32 = 852;
const ATTR_SKILL_BONUS_PCT: u32 = 292;
const ATTR_SUBSYSTEM_HI_MOD: u32 = 1374;
const ATTR_SUBSYSTEM_MED_MOD: u32 = 1375;
const ATTR_SUBSYSTEM_LOW_MOD: u32 = 1376;
const ATTR_SUBSYSTEM_LAUNCHER_MOD: u32 = 1369;

fn build_common(is_revenant: bool) -> Builder {
    let mut b = Builder::new();

    // Categories
    b.add_category(categories::SHIP, "Ship");
    b.add_category(categories::MODULE, "Module");
    b.add_category(categories::CHARGE, "Charge");
    b.add_category(categories::SKILL, "Skill");
    b.add_category(categories::DRONE, "Drone");
    b.add_category(categories::IMPLANT, "Implant");
    b.add_category(categories::SUBSYSTEM, "Subsystem");

    // Ship groups
    b.add_group(25, categories::SHIP, "Frigate");
    b.add_group(420, categories::SHIP, "Destroyer");
    b.add_group(26, categories::SHIP, "Cruiser");
    b.add_group(419, categories::SHIP, "Combat Battlecruiser");
    b.add_group(963, categories::SHIP, "Strategic Cruiser");

    // Module groups
    b.add_group(groups::PROJECTILE_WEAPON, categories::MODULE, "Projectile Weapon");
    b.add_group(groups::HYBRID_WEAPON, categories::MODULE, "Hybrid Weapon");
    b.add_group(groups::PRECURSOR_WEAPON, categories::MODULE, "Precursor Weapon");
    b.add_group(groups::MISSILE_LAUNCHER_RAPID_LIGHT, categories::MODULE, "Missile Launcher Rapid Light");
    b.add_group(groups::MISSILE_LAUNCHER_HEAVY, categories::MODULE, "Missile Launcher Heavy");
    b.add_group(71, categories::MODULE, "Energy Neutralizer");
    b.add_group(330, categories::MODULE, "Cloaking Device");
    b.add_group(46, categories::MODULE, "Propulsion Module");
    b.add_group(38, categories::MODULE, "Shield Extender");
    b.add_group(77, categories::MODULE, "Shield Hardener");
    b.add_group(40, categories::MODULE, "Shield Booster");
    b.add_group(52, categories::MODULE, "Warp Scrambler");
    b.add_group(65, categories::MODULE, "Stasis Web");
    b.add_group(61, categories::MODULE, "Capacitor Recharger");
    b.add_group(60, categories::MODULE, "Damage Control");
    b.add_group(59, categories::MODULE, "Gyrostabilizer");
    b.add_group(302, categories::MODULE, "Magnetic Field Stabilizer");
    b.add_group(367, categories::MODULE, "Ballistic Control System");
    b.add_group(645, categories::MODULE, "Drone Damage Amplifier");
    b.add_group(1996, categories::MODULE, "Entropic Radiation Sink");
    b.add_group(329, categories::MODULE, "Armor Plate");
    b.add_group(328, categories::MODULE, "Armor Hardener");
    b.add_group(groups::REACTIVE_ARMOR_HARDENER, categories::MODULE, "Armor Resistance Shift Hardener");
    b.add_group(62, categories::MODULE, "Armor Repair Unit");
    b.add_group(762, categories::MODULE, "Inertial Stabilizer");
    b.add_group(765, categories::MODULE, "Power Diagnostic System");
    b.add_group(285, categories::MODULE, "CPU Enhancer");
    b.add_group(groups::RIG_SHIELD, categories::MODULE, "Rig Shield");
    b.add_group(groups::RIG_ARMOR, categories::MODULE, "Rig Armor");
    b.add_group(groups::RIG_NAVIGATION, categories::MODULE, "Rig Navigation");
    b.add_group(groups::RIG_PROJECTILE, categories::MODULE, "Rig Projectile Weapon");
    b.add_group(groups::RIG_ENGINEERING, categories::MODULE, "Rig Engineering");

    // Charge groups
    b.add_group(83, categories::CHARGE, "Projectile Ammo");
    b.add_group(85, categories::CHARGE, "Hybrid Charge");
    b.add_group(384, categories::CHARGE, "Light Missile");
    b.add_group(385, categories::CHARGE, "Heavy Missile");
    b.add_group(1989, categories::CHARGE, "Exotic Plasma Charge");

    // Drone, Skill, Implant, Booster, Subsystem groups
    b.add_group(100, categories::DRONE, "Combat Drone");
    b.add_group(255, categories::SKILL, "Gunnery");
    b.add_group(256, categories::SKILL, "Missiles");
    b.add_group(257, categories::SKILL, "Spaceship Command");
    b.add_group(273, categories::SKILL, "Drones");
    b.add_group(1216, categories::SKILL, "Engineering");
    b.add_group(1210, categories::SKILL, "Armor");
    b.add_group(1209, categories::SKILL, "Shields");
    b.add_group(275, categories::SKILL, "Navigation");
    b.add_group(300, categories::IMPLANT, "Cyberimplant");
    b.add_group(groups::BOOSTER, categories::IMPLANT, "Booster");
    b.add_group(954, categories::SUBSYSTEM, "Defensive Systems");
    b.add_group(956, categories::SUBSYSTEM, "Offensive Systems");
    b.add_group(957, categories::SUBSYSTEM, "Propulsion Systems");
    b.add_group(958, categories::SUBSYSTEM, "Core Systems");

    // Market groups (for tree browsing)
    b.add_market_group(4, None, false, "Ships");
    b.add_market_group(9, None, false, "Ship Equipment");
    b.add_market_group(11, None, false, "Ammunition & Charges");
    b.add_market_group(157, None, false, "Drones");
    b.add_market_group(24, None, false, "Implants & Boosters");
    b.add_market_group(1111, None, false, "Rigs");
    b.add_market_group(1112, None, false, "Subsystems");

    // Dogma attributes (stackable flags match CCP SDE!)
    b.add_attr(attrs::MASS, "mass", 1.0, false, true);
    b.add_attr(attrs::CAPACITY, "capacity", 0.0, true, true);
    b.add_attr(attrs::MAX_VELOCITY, "maxVelocity", 0.0, true, false);
    b.add_attr(attrs::AGILITY, "agility", 1.0, false, false);
    b.add_attr(attrs::SIGNATURE_RADIUS, "signatureRadius", 100.0, false, false);
    b.add_attr(attrs::WARP_SPEED_MULTIPLIER, "warpSpeedMultiplier", 1.0, true, false);
    b.add_attr(attrs::BASE_WARP_SPEED, "baseWarpSpeed", 1.0, true, true);
    b.add_attr(attrs::SPEED_FACTOR, "speedFactor", 0.0, true, false);
    b.add_attr(ATTR_SPEED_BOOST_FACTOR, "speedBoostFactor", 0.0, true, true);
    b.add_attr(attrs::MASS_ADDITION, "massAddition", 0.0, false, true);
    b.add_attr(attrs::SIGNATURE_RADIUS_BONUS, "signatureRadiusBonus", 0.0, false, false);

    b.add_attr(attrs::POWER_OUTPUT, "powerOutput", 0.0, true, true);
    b.add_attr(attrs::CPU_OUTPUT, "cpuOutput", 0.0, true, true);
    b.add_attr(attrs::POWER, "power", 0.0, false, true);
    b.add_attr(attrs::CPU, "cpu", 0.0, false, true);
    b.add_attr(attrs::HI_SLOTS, "hiSlots", 0.0, true, true);
    b.add_attr(attrs::MED_SLOTS, "medSlots", 0.0, true, true);
    b.add_attr(attrs::LOW_SLOTS, "lowSlots", 0.0, true, true);
    b.add_attr(attrs::RIG_SLOTS, "rigSlots", 0.0, true, true);
    b.add_attr(attrs::UPGRADE_CAPACITY, "upgradeCapacity", 400.0, true, true);
    b.add_attr(attrs::UPGRADE_COST, "upgradeCost", 0.0, false, true);
    b.add_attr(attrs::TURRET_SLOTS_LEFT, "turretSlotsLeft", 0.0, true, true);
    b.add_attr(attrs::LAUNCHER_SLOTS_LEFT, "launcherSlotsLeft", 0.0, true, true);
    b.add_attr(attrs::MAX_SUBSYSTEMS, "maxSubSystems", 0.0, true, true);
    b.add_attr(attrs::META_LEVEL, "metaLevel", 0.0, true, true);

    b.add_attr(attrs::CAPACITOR_NEED, "capacitorNeed", 0.0, false, true);
    b.add_attr(attrs::RECHARGE_RATE, "rechargeRate", 100_000.0, false, true);
    b.add_attr(attrs::CAPACITOR_CAPACITY, "capacitorCapacity", 100.0, true, true);
    b.add_attr(attrs::HP, "hp", 100.0, true, true);
    b.add_attr(attrs::SHIELD_CAPACITY, "shieldCapacity", 100.0, true, true);
    b.add_attr(attrs::ARMOR_HP, "armorHP", 100.0, true, true);
    b.add_attr(attrs::SHIELD_RECHARGE_RATE, "shieldRechargeRate", 600_000.0, false, true);
    b.add_attr(attrs::SHIELD_BONUS, "shieldBonus", 0.0, true, true);
    b.add_attr(attrs::ARMOR_DAMAGE_AMOUNT, "armorDamageAmount", 0.0, true, true);
    b.add_attr(attrs::STRUCTURE_DAMAGE_AMOUNT, "structureDamageAmount", 0.0, true, true);

    // Resistances are NON-STACKABLE in EVE!
    for &(aid, name) in &[
        (attrs::EM_DAMAGE_RESONANCE, "emDamageResonance"),
        (attrs::THERMAL_DAMAGE_RESONANCE, "thermalDamageResonance"),
        (attrs::KINETIC_DAMAGE_RESONANCE, "kineticDamageResonance"),
        (attrs::EXPLOSIVE_DAMAGE_RESONANCE, "explosiveDamageResonance"),
        (attrs::ARMOR_EM_DAMAGE_RESONANCE, "armorEmDamageResonance"),
        (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, "armorThermalDamageResonance"),
        (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, "armorKineticDamageResonance"),
        (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, "armorExplosiveDamageResonance"),
        (attrs::SHIELD_EM_DAMAGE_RESONANCE, "shieldEmDamageResonance"),
        (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, "shieldThermalDamageResonance"),
        (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, "shieldKineticDamageResonance"),
        (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, "shieldExplosiveDamageResonance"),
    ] {
        b.add_attr(aid, name, 1.0, false, false);
    }

    // Offense attributes (damageMultiplier & speed are NON-STACKABLE!)
    b.add_attr(attrs::DAMAGE_MULTIPLIER, "damageMultiplier", 1.0, true, false);
    b.add_attr(attrs::SPEED, "speed", 0.0, false, false);
    b.add_attr(attrs::DURATION, "duration", 0.0, false, true);
    b.add_attr(attrs::MAX_RANGE, "maxRange", 0.0, true, false);
    b.add_attr(attrs::FALLOFF, "falloff", 0.0, true, false);
    b.add_attr(attrs::TRACKING_SPEED, "trackingSpeed", 0.0, true, false);
    b.add_attr(attrs::EM_DAMAGE, "emDamage", 0.0, true, true);
    b.add_attr(attrs::THERMAL_DAMAGE, "thermalDamage", 0.0, true, true);
    b.add_attr(attrs::KINETIC_DAMAGE, "kineticDamage", 0.0, true, true);
    b.add_attr(attrs::EXPLOSIVE_DAMAGE, "explosiveDamage", 0.0, true, true);
    b.add_attr(attrs::CHARGE_SIZE, "chargeSize", 0.0, true, true);
    b.add_attr(attrs::CHARGE_GROUP_1, "chargeGroup1", 0.0, true, true);
    b.add_attr(attrs::DAMAGE_MULTIPLIER_BONUS_PER_CYCLE, "damageMultiplierBonusPerCycle", 0.0, true, true);
    b.add_attr(attrs::DAMAGE_MULTIPLIER_BONUS_MAX, "damageMultiplierBonusMax", 0.0, true, true);

    // Targeting & drones
    b.add_attr(attrs::MAX_TARGET_RANGE, "maxTargetRange", 20_000.0, true, false);
    b.add_attr(attrs::MAX_LOCKED_TARGETS, "maxLockedTargets", 5.0, true, true);
    b.add_attr(attrs::SCAN_RESOLUTION, "scanResolution", 300.0, true, false);
    b.add_attr(attrs::SCAN_RADAR_STRENGTH, "scanRadarStrength", 0.0, true, false);
    b.add_attr(attrs::SCAN_LADAR_STRENGTH, "scanLadarStrength", 0.0, true, false);
    b.add_attr(attrs::SCAN_MAGNETOMETRIC_STRENGTH, "scanMagnetometricStrength", 0.0, true, false);
    b.add_attr(attrs::SCAN_GRAVIMETRIC_STRENGTH, "scanGravimetricStrength", 0.0, true, false);
    b.add_attr(attrs::DRONE_CAPACITY, "droneCapacity", 0.0, true, true);
    b.add_attr(attrs::DRONE_BANDWIDTH, "droneBandwidth", 0.0, true, true);
    b.add_attr(attrs::DRONE_BANDWIDTH_USED, "droneBandwidthUsed", 0.0, false, true);
    b.add_attr(attrs::MAX_ACTIVE_DRONES, "maxActiveDrones", 0.0, true, true);
    b.add_attr(attrs::SKILL_LEVEL, "skillLevel", 0.0, true, true);
    b.add_attr(attrs::REQUIRED_SKILL_1, "requiredSkill1", 0.0, true, true);
    b.add_attr(attrs::RESISTANCE_SHIFT_AMOUNT, "resistanceShiftAmount", 6.0, true, true);

    // Standard slot & hardpoint marker effects
    b.add_effect(effects::LO_POWER, effects::CAT_PASSIVE, vec![]);
    b.add_effect(effects::HI_POWER, effects::CAT_PASSIVE, vec![]);
    b.add_effect(effects::MED_POWER, effects::CAT_PASSIVE, vec![]);
    b.add_effect(effects::ONLINE, effects::CAT_ONLINE, vec![]);
    b.add_effect(effects::RIG_SLOT, effects::CAT_PASSIVE, vec![]);
    b.add_effect(effects::SUBSYSTEM, effects::CAT_PASSIVE, vec![]);
    b.add_effect(effects::TURRET_FITTED, effects::CAT_ACTIVE, vec![]);
    b.add_effect(effects::LAUNCHER_FITTED, effects::CAT_ACTIVE, vec![]);
    b.add_effect(effects::ADAPTIVE_ARMOR_HARDENER, effects::CAT_ACTIVE, vec![]);

    // Module functional effects
    // 1001: Shield Extender (passive/online flat shield capacity + sig radius)
    b.add_effect(
        1001,
        effects::CAT_ONLINE,
        vec![
            m_ship(attrs::SHIELD_CAPACITY, ATTR_SHIELD_CAPACITY_BONUS, ModifierOp::ModAdd),
            m_ship(attrs::SIGNATURE_RADIUS, attrs::SIGNATURE_RADIUS_BONUS, ModifierOp::ModAdd),
        ],
    );
    // 1002: Shield Hardener (active resonance reduction on shield)
    b.add_effect(
        1002,
        effects::CAT_ACTIVE,
        vec![
            m_ship(attrs::SHIELD_EM_DAMAGE_RESONANCE, ATTR_SHIELD_EM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, ATTR_SHIELD_THM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, ATTR_SHIELD_KIN_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, ATTR_SHIELD_EXP_RES_BONUS, ModifierOp::PostPercent),
        ],
    );
    // 1003: Shield Hardener Overload (+15% bonus to resistance bonuses)
    b.add_effect(
        1003,
        effects::CAT_OVERLOAD,
        vec![
            m_item(ATTR_SHIELD_EM_RES_BONUS, attrs::OVERLOAD_HARDENING_BONUS, ModifierOp::PostPercent),
            m_item(ATTR_SHIELD_THM_RES_BONUS, attrs::OVERLOAD_HARDENING_BONUS, ModifierOp::PostPercent),
            m_item(ATTR_SHIELD_KIN_RES_BONUS, attrs::OVERLOAD_HARDENING_BONUS, ModifierOp::PostPercent),
            m_item(ATTR_SHIELD_EXP_RES_BONUS, attrs::OVERLOAD_HARDENING_BONUS, ModifierOp::PostPercent),
        ],
    );
    // 1004: Damage Control (online hull/armor/shield resists)
    b.add_effect(
        1004,
        effects::CAT_ONLINE,
        vec![
            m_ship(attrs::SHIELD_EM_DAMAGE_RESONANCE, ATTR_SHIELD_EM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, ATTR_SHIELD_THM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, ATTR_SHIELD_KIN_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, ATTR_SHIELD_EXP_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::ARMOR_EM_DAMAGE_RESONANCE, ATTR_ARMOR_EM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, ATTR_ARMOR_THM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, ATTR_ARMOR_KIN_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, ATTR_ARMOR_EXP_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::EM_DAMAGE_RESONANCE, ATTR_HULL_EM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::THERMAL_DAMAGE_RESONANCE, ATTR_HULL_THM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::KINETIC_DAMAGE_RESONANCE, ATTR_HULL_KIN_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::EXPLOSIVE_DAMAGE_RESONANCE, ATTR_HULL_EXP_RES_BONUS, ModifierOp::PostPercent),
        ],
    );
    // 1005: Armor Plate (online armor HP + mass addition)
    b.add_effect(
        1005,
        effects::CAT_ONLINE,
        vec![
            m_ship(attrs::ARMOR_HP, ATTR_ARMOR_HP_BONUS, ModifierOp::ModAdd),
            m_ship(attrs::MASS, attrs::MASS_ADDITION, ModifierOp::ModAdd),
        ],
    );
    // 1006: Energized Armor Membrane (online armor resists)
    b.add_effect(
        1006,
        effects::CAT_ONLINE,
        vec![
            m_ship(attrs::ARMOR_EM_DAMAGE_RESONANCE, ATTR_ARMOR_EM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, ATTR_ARMOR_THM_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, ATTR_ARMOR_KIN_RES_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, ATTR_ARMOR_EXP_RES_BONUS, ModifierOp::PostPercent),
        ],
    );
    // 1007: Gyrostabilizer (online projectile damageMultiplier & speed)
    b.add_effect(
        1007,
        effects::CAT_ONLINE,
        vec![
            m_loc_group(groups::PROJECTILE_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(groups::PROJECTILE_WEAPON, attrs::SPEED, ATTR_ROF_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    // 1008: Magnetic Field Stabilizer (online hybrid damageMultiplier & speed)
    b.add_effect(
        1008,
        effects::CAT_ONLINE,
        vec![
            m_loc_group(groups::HYBRID_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(groups::HYBRID_WEAPON, attrs::SPEED, ATTR_ROF_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    // 1009: Ballistic Control System (online missile charge dmg & launcher speed)
    b.add_effect(
        1009,
        effects::CAT_ONLINE,
        vec![
            m_loc_group(groups::MISSILE_LAUNCHER_RAPID_LIGHT, attrs::SPEED, ATTR_ROF_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(groups::MISSILE_LAUNCHER_HEAVY, attrs::SPEED, ATTR_ROF_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(384, attrs::EM_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(384, attrs::THERMAL_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(384, attrs::KINETIC_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(384, attrs::EXPLOSIVE_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(385, attrs::EM_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(385, attrs::THERMAL_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(385, attrs::KINETIC_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(385, attrs::EXPLOSIVE_DAMAGE, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    // 1010: Drone Damage Amplifier
    b.add_effect(
        1010,
        effects::CAT_ONLINE,
        vec![ModifierInfo {
            domain: ModifierDomain::Char,
            func: ModifierFunc::LocationGroupModifier,
            modified_attribute_id: attrs::DAMAGE_MULTIPLIER,
            modifying_attribute_id: ATTR_DRONE_DMG_BONUS_PCT,
            operation: ModifierOp::PostPercent,
            group_id: Some(100),
            skill_type_id: None,
        }],
    );
    // 1011: Entropic Radiation Sink
    b.add_effect(
        1011,
        effects::CAT_ONLINE,
        vec![
            m_loc_group(groups::PRECURSOR_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(groups::PRECURSOR_WEAPON, attrs::SPEED, ATTR_ROF_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    // 1012: Cap Recharger (online rechargeRate bonus)
    b.add_effect(
        1012,
        effects::CAT_ONLINE,
        vec![m_ship(attrs::RECHARGE_RATE, ATTR_CAP_RECHARGE_BONUS_PCT, ModifierOp::PostPercent)],
    );
    // 1013: Nanofiber Internal Structure (agility + velocity + hull HP penalty)
    b.add_effect(
        1013,
        effects::CAT_ONLINE,
        vec![
            m_ship(attrs::AGILITY, ATTR_AGILITY_BONUS_PCT, ModifierOp::PostPercent),
            m_ship(attrs::MAX_VELOCITY, ATTR_VELOCITY_BONUS_PCT, ModifierOp::PostPercent),
            m_ship(attrs::HP, ATTR_HULL_HP_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    // 1014: Power Diagnostic System
    b.add_effect(
        1014,
        effects::CAT_ONLINE,
        vec![
            m_ship(attrs::POWER_OUTPUT, ATTR_POWER_OUTPUT_BONUS_PCT, ModifierOp::PostPercent),
            m_ship(attrs::SHIELD_CAPACITY, ATTR_SHIELD_CAPACITY_BONUS_PCT, ModifierOp::PostPercent),
            m_ship(attrs::CAPACITOR_CAPACITY, ATTR_CAP_CAPACITY_BONUS_PCT, ModifierOp::PostPercent),
            m_ship(attrs::RECHARGE_RATE, ATTR_CAP_RECHARGE_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    // 1015: Co-Processor
    b.add_effect(
        1015,
        effects::CAT_ONLINE,
        vec![m_ship(attrs::CPU_OUTPUT, ATTR_CPU_OUTPUT_BONUS_PCT, ModifierOp::PostPercent)],
    );
    // 1016: Propmod active (MWD sig radius bloom + mass addition; velocity handled by EVE prop formula)
    b.add_effect(
        1016,
        effects::CAT_ACTIVE,
        vec![
            m_ship(attrs::SIGNATURE_RADIUS, attrs::SIGNATURE_RADIUS_BONUS, ModifierOp::PostPercent),
            m_ship(attrs::MASS, attrs::MASS_ADDITION, ModifierOp::ModAdd),
        ],
    );
    // 1017: Propmod overload (+50% speedFactor)
    b.add_effect(
        1017,
        effects::CAT_OVERLOAD,
        vec![m_item(attrs::SPEED_FACTOR, attrs::OVERLOAD_SPEED_FACTOR_BONUS, ModifierOp::PostPercent)],
    );
    // 1018: Turret overload (-15% speed / RoF)
    b.add_effect(
        1018,
        effects::CAT_OVERLOAD,
        vec![m_item(attrs::SPEED, attrs::OVERLOAD_ROF_BONUS, ModifierOp::PostPercent)],
    );
    // 1019: Shield Booster overload (+20% shieldBonus, -15% duration)
    b.add_effect(
        1019,
        effects::CAT_OVERLOAD,
        vec![
            m_item(attrs::SHIELD_BONUS, attrs::OVERLOAD_SHIELD_BONUS, ModifierOp::PostPercent),
            m_item(attrs::DURATION, attrs::OVERLOAD_ROF_BONUS, ModifierOp::PostPercent),
        ],
    );
    // 1020: Armor Repairer overload (+15% repair, -15% duration)
    b.add_effect(
        1020,
        effects::CAT_OVERLOAD,
        vec![
            m_item(attrs::ARMOR_DAMAGE_AMOUNT, attrs::OVERLOAD_ARMOR_DAMAGE_AMOUNT, ModifierOp::PostPercent),
            m_item(attrs::DURATION, attrs::OVERLOAD_ROF_BONUS, ModifierOp::PostPercent),
        ],
    );
    // 1021: Core Defense Field Extender Rig (shield capacity % + sig radius penalty)
    b.add_effect(
        1021,
        effects::CAT_PASSIVE,
        vec![
            m_ship(attrs::SHIELD_CAPACITY, ATTR_SHIELD_CAPACITY_BONUS_PCT, ModifierOp::PostPercent),
            m_ship(attrs::SIGNATURE_RADIUS, attrs::SIGNATURE_RADIUS_BONUS, ModifierOp::PostPercent),
        ],
    );
    // 1022: Trimark Armor Pump Rig (armor HP % + velocity penalty)
    b.add_effect(
        1022,
        effects::CAT_PASSIVE,
        vec![
            m_ship(attrs::ARMOR_HP, ATTR_ARMOR_HP_BONUS_PERCENT, ModifierOp::PostPercent),
            m_ship(attrs::MAX_VELOCITY, ATTR_VELOCITY_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    // 1023: Auxiliary Thrusters Rig
    b.add_effect(
        1023,
        effects::CAT_PASSIVE,
        vec![m_ship(attrs::MAX_VELOCITY, ATTR_VELOCITY_BONUS_PCT, ModifierOp::PostPercent)],
    );
    // 1024: Projectile Burst Aerator Rig
    b.add_effect(
        1024,
        effects::CAT_PASSIVE,
        vec![m_loc_group(groups::PROJECTILE_WEAPON, attrs::SPEED, ATTR_ROF_BONUS_PCT, ModifierOp::PostPercent)],
    );
    // 1025: Semiconductor Memory Cell Rig
    b.add_effect(
        1025,
        effects::CAT_PASSIVE,
        vec![m_ship(attrs::CAPACITOR_CAPACITY, ATTR_CAP_CAPACITY_BONUS_PCT, ModifierOp::PostPercent)],
    );
    // 1026: Active generic module (e.g. shield booster / armor rep / scram / web / neut)
    b.add_effect(1026, effects::CAT_ACTIVE, vec![]);

    // Implant & Booster effects
    b.add_effect(
        1030,
        effects::CAT_ONLINE,
        vec![m_ship(attrs::MAX_VELOCITY, ATTR_VELOCITY_BONUS_PCT, ModifierOp::PostPercent)],
    );
    b.add_effect(
        1031,
        effects::CAT_ONLINE,
        vec![
            m_loc_group(groups::PROJECTILE_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(groups::HYBRID_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
            m_loc_group(groups::PRECURSOR_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_DAMAGE_MULT_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );
    b.add_effect(
        1032,
        effects::CAT_ONLINE,
        vec![m_ship(attrs::SHIELD_CAPACITY, ATTR_SHIELD_CAPACITY_BONUS_PCT, ModifierOp::PostPercent)],
    );
    b.add_effect(
        1033,
        effects::CAT_ONLINE,
        vec![m_loc_group(40, attrs::SHIELD_BONUS, ATTR_SHIELD_BOOST_BONUS_PCT, ModifierOp::PostPercent)],
    );
    b.add_effect(
        1034,
        effects::CAT_ONLINE,
        vec![m_loc_group(62, attrs::ARMOR_DAMAGE_AMOUNT, ATTR_ARMOR_REP_BONUS_PCT, ModifierOp::PostPercent)],
    );

    // Subsystem effects (Tengu T3C slots + stats)
    b.add_effect(
        1040,
        effects::CAT_PASSIVE,
        vec![
            m_ship(attrs::HI_SLOTS, ATTR_SUBSYSTEM_HI_MOD, ModifierOp::ModAdd),
            m_ship(attrs::MED_SLOTS, ATTR_SUBSYSTEM_MED_MOD, ModifierOp::ModAdd),
            m_ship(attrs::LOW_SLOTS, ATTR_SUBSYSTEM_LOW_MOD, ModifierOp::ModAdd),
            m_ship(attrs::LAUNCHER_SLOTS_LEFT, ATTR_SUBSYSTEM_LAUNCHER_MOD, ModifierOp::ModAdd),
            m_ship(attrs::CPU_OUTPUT, attrs::CPU_OUTPUT, ModifierOp::ModAdd),
            m_ship(attrs::POWER_OUTPUT, attrs::POWER_OUTPUT, ModifierOp::ModAdd),
            m_ship(attrs::SHIELD_CAPACITY, ATTR_SHIELD_CAPACITY_BONUS, ModifierOp::ModAdd),
            m_ship(attrs::CAPACITOR_CAPACITY, attrs::CAPACITOR_CAPACITY, ModifierOp::ModAdd),
            m_ship(attrs::MAX_VELOCITY, ATTR_VELOCITY_BONUS_PCT, ModifierOp::PostPercent),
        ],
    );

    // Skill effects (each skill stores per-level bonus in ATTR_SKILL_BONUS_PCT, scaled by skillLevel)
    b.add_effect(2001, effects::CAT_ONLINE, vec![m_ship(attrs::CPU_OUTPUT, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2002, effects::CAT_ONLINE, vec![m_ship(attrs::POWER_OUTPUT, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2003, effects::CAT_ONLINE, vec![m_ship(attrs::ARMOR_HP, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2004, effects::CAT_ONLINE, vec![m_ship(attrs::HP, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2005, effects::CAT_ONLINE, vec![m_ship(attrs::SHIELD_CAPACITY, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2006, effects::CAT_ONLINE, vec![m_ship(attrs::SHIELD_RECHARGE_RATE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2007, effects::CAT_ONLINE, vec![m_ship(attrs::CAPACITOR_CAPACITY, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2008, effects::CAT_ONLINE, vec![m_ship(attrs::RECHARGE_RATE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2009, effects::CAT_ONLINE, vec![m_ship(attrs::MAX_VELOCITY, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2010, effects::CAT_ONLINE, vec![m_ship(attrs::AGILITY, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2011, effects::CAT_ONLINE, vec![m_char(attrs::MAX_ACTIVE_DRONES, attrs::SKILL_LEVEL, ModifierOp::ModAdd)]);
    b.add_effect(2012, effects::CAT_ONLINE, vec![ModifierInfo {
        domain: ModifierDomain::Char,
        func: ModifierFunc::LocationGroupModifier,
        modified_attribute_id: attrs::DAMAGE_MULTIPLIER,
        modifying_attribute_id: ATTR_SKILL_BONUS_PCT,
        operation: ModifierOp::PostPercent,
        group_id: Some(100),
        skill_type_id: None,
    }]);
    b.add_effect(2013, effects::CAT_ONLINE, vec![
        m_loc_group(groups::PROJECTILE_WEAPON, attrs::SPEED, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(groups::HYBRID_WEAPON, attrs::SPEED, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(groups::PRECURSOR_WEAPON, attrs::SPEED, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
    ]);
    b.add_effect(2014, effects::CAT_ONLINE, vec![
        m_loc_group(groups::PROJECTILE_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(groups::HYBRID_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(groups::PRECURSOR_WEAPON, attrs::DAMAGE_MULTIPLIER, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
    ]);
    b.add_effect(2015, effects::CAT_ONLINE, vec![
        m_loc_group(groups::MISSILE_LAUNCHER_RAPID_LIGHT, attrs::SPEED, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(groups::MISSILE_LAUNCHER_HEAVY, attrs::SPEED, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
    ]);
    b.add_effect(2016, effects::CAT_ONLINE, vec![
        m_loc_group(384, attrs::EM_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(384, attrs::THERMAL_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(384, attrs::KINETIC_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(384, attrs::EXPLOSIVE_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(385, attrs::EM_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(385, attrs::THERMAL_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(385, attrs::KINETIC_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
        m_loc_group(385, attrs::EXPLOSIVE_DAMAGE, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent),
    ]);
    b.add_effect(2017, effects::CAT_ONLINE, vec![m_loc_skill(3301, attrs::DAMAGE_MULTIPLIER, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2018, effects::CAT_ONLINE, vec![m_loc_skill(3304, attrs::DAMAGE_MULTIPLIER, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2019, effects::CAT_ONLINE, vec![m_loc_skill(3302, attrs::DAMAGE_MULTIPLIER, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);
    b.add_effect(2020, effects::CAT_ONLINE, vec![m_owner_skill(47870, attrs::DAMAGE_MULTIPLIER, ATTR_SKILL_BONUS_PCT, ModifierOp::PostPercent)]);

    // --- Skills ---
    let skills: &[(u32, &str, u32, f64, u32)] = &[
        (3426, "CPU Management", 1216, 5.0, 2001),
        (3413, "Power Grid Management", 1216, 5.0, 2002),
        (3394, "Hull Upgrades", 1210, 5.0, 2003),
        (3392, "Mechanics", 1210, 5.0, 2004),
        (3419, "Shield Management", 1209, 5.0, 2005),
        (3416, "Shield Operation", 1209, -5.0, 2006),
        (3418, "Capacitor Management", 1216, 5.0, 2007),
        (3417, "Capacitor Systems Operation", 1216, -5.0, 2008),
        (3449, "Navigation", 275, 5.0, 2009),
        (3453, "Evasive Maneuvering", 275, -5.0, 2010),
        (3436, "Drones", 273, 1.0, 2011),
        (3442, "Drone Interfacing", 273, 10.0, 2012),
        (3300, "Gunnery", 255, -2.0, 2013),
        (3310, "Rapid Firing", 255, -4.0, 2013),
        (3312, "Surgical Strike", 255, 3.0, 2014),
        (3319, "Missile Launcher Operation", 256, -2.0, 2015),
        (21071, "Rapid Launch", 256, -3.0, 2015),
        (20312, "Warhead Upgrades", 256, 2.0, 2016),
        (3301, "Small Projectile Turret", 255, 5.0, 2017),
        (3304, "Medium Projectile Turret", 255, 5.0, 2018),
        (3302, "Small Hybrid Turret", 255, 5.0, 2019),
        (47870, "Medium Precursor Weapon", 255, 5.0, 2020),
    ];
    for &(tid, name, gid, bonus, eid) in skills {
        b.add_type(
            tid,
            name,
            gid,
            categories::SKILL,
            None,
            0.0,
            0.01,
            0.0,
            0.0,
            None,
            None,
            vec![(ATTR_SKILL_BONUS_PCT, bonus)],
            vec![eid],
        );
    }

    // --- Ships (real EVE Online IDs and realistic base attributes) ---
    // Balance differences between Equinox 22.01 (is_revenant=false) and Revenant 22.02 (is_revenant=true)
    let rifter_pg = if is_revenant { 48.0 } else { 44.0 };
    let rifter_armor = if is_revenant { 500.0 } else { 450.0 };
    let caracal_cpu = if is_revenant { 355.0 } else { 340.0 };
    let caracal_shield = if is_revenant { 1525.0 } else { 1450.0 };
    let vedmak_armor = if is_revenant { 1850.0 } else { 1750.0 };

    // 587: Rifter (Minmatar Frigate)
    b.add_type(
        587, "Rifter", 25, categories::SHIP, Some(4),
        1_067_000.0, 27_289.0, 140.0, 38.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 3.0), (attrs::MED_SLOTS, 3.0), (attrs::LOW_SLOTS, 4.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 3.0), (attrs::LAUNCHER_SLOTS_LEFT, 0.0),
            (attrs::CPU_OUTPUT, 130.0), (attrs::POWER_OUTPUT, rifter_pg), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 450.0), (attrs::SHIELD_RECHARGE_RATE, 625_000.0),
            (attrs::ARMOR_HP, rifter_armor), (attrs::HP, 380.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.4), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.65),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 250.0), (attrs::RECHARGE_RATE, 125_000.0),
            (attrs::MAX_VELOCITY, 365.0), (attrs::AGILITY, 3.3), (attrs::SIGNATURE_RADIUS, 35.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 5.0),
            (attrs::MAX_TARGET_RANGE, 27_500.0), (attrs::MAX_LOCKED_TARGETS, 4.0),
            (attrs::SCAN_RESOLUTION, 600.0), (attrs::SCAN_LADAR_STRENGTH, 8.0),
            (attrs::DRONE_CAPACITY, 0.0), (attrs::DRONE_BANDWIDTH, 0.0),
        ],
        vec![],
    );

    // 593: Tristan (Gallente Drone Frigate)
    b.add_type(
        593, "Tristan", 25, categories::SHIP, Some(4),
        1_110_000.0, 29_500.0, 145.0, 40.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 3.0), (attrs::MED_SLOTS, 3.0), (attrs::LOW_SLOTS, 3.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 2.0), (attrs::LAUNCHER_SLOTS_LEFT, 0.0),
            (attrs::CPU_OUTPUT, 140.0), (attrs::POWER_OUTPUT, 38.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 420.0), (attrs::SHIELD_RECHARGE_RATE, 625_000.0),
            (attrs::ARMOR_HP, 450.0), (attrs::HP, 480.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.5), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.65),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.65), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 300.0), (attrs::RECHARGE_RATE, 150_000.0),
            (attrs::MAX_VELOCITY, 340.0), (attrs::AGILITY, 3.34), (attrs::SIGNATURE_RADIUS, 41.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 5.0),
            (attrs::MAX_TARGET_RANGE, 35_000.0), (attrs::MAX_LOCKED_TARGETS, 5.0),
            (attrs::SCAN_RESOLUTION, 540.0), (attrs::SCAN_MAGNETOMETRIC_STRENGTH, 9.0),
            (attrs::DRONE_CAPACITY, 40.0), (attrs::DRONE_BANDWIDTH, 25.0),
        ],
        vec![],
    );

    // 603: Merlin (Caldari Shield Frigate)
    b.add_type(
        603, "Merlin", 25, categories::SHIP, Some(4),
        1_090_000.0, 26_000.0, 150.0, 38.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 3.0), (attrs::MED_SLOTS, 4.0), (attrs::LOW_SLOTS, 3.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 3.0), (attrs::LAUNCHER_SLOTS_LEFT, 0.0),
            (attrs::CPU_OUTPUT, 165.0), (attrs::POWER_OUTPUT, 45.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 550.0), (attrs::SHIELD_RECHARGE_RATE, 625_000.0),
            (attrs::ARMOR_HP, 320.0), (attrs::HP, 350.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.5), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.55),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 290.0), (attrs::RECHARGE_RATE, 145_000.0),
            (attrs::MAX_VELOCITY, 315.0), (attrs::AGILITY, 3.55), (attrs::SIGNATURE_RADIUS, 40.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 5.0),
            (attrs::MAX_TARGET_RANGE, 40_000.0), (attrs::MAX_LOCKED_TARGETS, 5.0),
            (attrs::SCAN_RESOLUTION, 560.0), (attrs::SCAN_GRAVIMETRIC_STRENGTH, 11.0),
            (attrs::DRONE_CAPACITY, 0.0), (attrs::DRONE_BANDWIDTH, 0.0),
        ],
        vec![],
    );

    // 16242: Thrasher (Minmatar Destroyer)
    b.add_type(
        16242, "Thrasher", 420, categories::SHIP, Some(4),
        1_500_000.0, 52_000.0, 350.0, 62.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 8.0), (attrs::MED_SLOTS, 3.0), (attrs::LOW_SLOTS, 2.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 7.0), (attrs::LAUNCHER_SLOTS_LEFT, 1.0),
            (attrs::CPU_OUTPUT, 195.0), (attrs::POWER_OUTPUT, 68.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 750.0), (attrs::SHIELD_RECHARGE_RATE, 625_000.0),
            (attrs::ARMOR_HP, 600.0), (attrs::HP, 650.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.4), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.65),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 410.0), (attrs::RECHARGE_RATE, 180_000.0),
            (attrs::MAX_VELOCITY, 310.0), (attrs::AGILITY, 3.6), (attrs::SIGNATURE_RADIUS, 62.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 4.5),
            (attrs::MAX_TARGET_RANGE, 42_500.0), (attrs::MAX_LOCKED_TARGETS, 6.0),
            (attrs::SCAN_RESOLUTION, 440.0), (attrs::SCAN_LADAR_STRENGTH, 10.0),
            (attrs::DRONE_CAPACITY, 0.0), (attrs::DRONE_BANDWIDTH, 0.0),
        ],
        vec![],
    );

    // 621: Caracal (Caldari Missile Cruiser)
    b.add_type(
        621, "Caracal", 26, categories::SHIP, Some(4),
        11_250_000.0, 114_000.0, 415.0, 128.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 5.0), (attrs::MED_SLOTS, 5.0), (attrs::LOW_SLOTS, 4.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 0.0), (attrs::LAUNCHER_SLOTS_LEFT, 5.0),
            (attrs::CPU_OUTPUT, caracal_cpu), (attrs::POWER_OUTPUT, 675.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, caracal_shield), (attrs::SHIELD_RECHARGE_RATE, 1_125_000.0),
            (attrs::ARMOR_HP, 900.0), (attrs::HP, 1000.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.5), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.55),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 1300.0), (attrs::RECHARGE_RATE, 325_000.0),
            (attrs::MAX_VELOCITY, 240.0), (attrs::AGILITY, 0.56), (attrs::SIGNATURE_RADIUS, 130.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 3.0),
            (attrs::MAX_TARGET_RANGE, 65_000.0), (attrs::MAX_LOCKED_TARGETS, 6.0),
            (attrs::SCAN_RESOLUTION, 285.0), (attrs::SCAN_GRAVIMETRIC_STRENGTH, 16.0),
            (attrs::DRONE_CAPACITY, 10.0), (attrs::DRONE_BANDWIDTH, 10.0),
        ],
        vec![],
    );

    // 626: Vexor (Gallente Drone Cruiser)
    b.add_type(
        626, "Vexor", 26, categories::SHIP, Some(4),
        11_520_000.0, 115_000.0, 480.0, 135.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 4.0), (attrs::MED_SLOTS, 4.0), (attrs::LOW_SLOTS, 5.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 4.0), (attrs::LAUNCHER_SLOTS_LEFT, 0.0),
            (attrs::CPU_OUTPUT, 320.0), (attrs::POWER_OUTPUT, 750.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 1100.0), (attrs::SHIELD_RECHARGE_RATE, 1_125_000.0),
            (attrs::ARMOR_HP, 1500.0), (attrs::HP, 1650.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.5), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.65),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.65), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 1450.0), (attrs::RECHARGE_RATE, 350_000.0),
            (attrs::MAX_VELOCITY, 225.0), (attrs::AGILITY, 0.57), (attrs::SIGNATURE_RADIUS, 135.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 3.0),
            (attrs::MAX_TARGET_RANGE, 55_000.0), (attrs::MAX_LOCKED_TARGETS, 6.0),
            (attrs::SCAN_RESOLUTION, 270.0), (attrs::SCAN_MAGNETOMETRIC_STRENGTH, 15.0),
            (attrs::DRONE_CAPACITY, 125.0), (attrs::DRONE_BANDWIDTH, 75.0),
        ],
        vec![],
    );

    // 629: Rupture (Minmatar Projectile Cruiser)
    b.add_type(
        629, "Rupture", 26, categories::SHIP, Some(4),
        10_850_000.0, 108_000.0, 440.0, 125.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 5.0), (attrs::MED_SLOTS, 4.0), (attrs::LOW_SLOTS, 5.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 4.0), (attrs::LAUNCHER_SLOTS_LEFT, 2.0),
            (attrs::CPU_OUTPUT, 325.0), (attrs::POWER_OUTPUT, 920.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 1350.0), (attrs::SHIELD_RECHARGE_RATE, 1_125_000.0),
            (attrs::ARMOR_HP, 1550.0), (attrs::HP, 1400.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.4), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.65),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 1250.0), (attrs::RECHARGE_RATE, 310_000.0),
            (attrs::MAX_VELOCITY, 250.0), (attrs::AGILITY, 0.54), (attrs::SIGNATURE_RADIUS, 125.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 3.0),
            (attrs::MAX_TARGET_RANGE, 48_000.0), (attrs::MAX_LOCKED_TARGETS, 6.0),
            (attrs::SCAN_RESOLUTION, 300.0), (attrs::SCAN_LADAR_STRENGTH, 14.0),
            (attrs::DRONE_CAPACITY, 30.0), (attrs::DRONE_BANDWIDTH, 30.0),
        ],
        vec![],
    );

    // 47270: Vedmak (Triglavian Spool Cruiser)
    b.add_type(
        47270, "Vedmak", 26, categories::SHIP, Some(4),
        10_150_000.0, 95_000.0, 420.0, 120.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 4.0), (attrs::MED_SLOTS, 4.0), (attrs::LOW_SLOTS, 6.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 1.0), (attrs::LAUNCHER_SLOTS_LEFT, 0.0),
            (attrs::CPU_OUTPUT, 385.0), (attrs::POWER_OUTPUT, 980.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 1100.0), (attrs::SHIELD_RECHARGE_RATE, 1_100_000.0),
            (attrs::ARMOR_HP, vedmak_armor), (attrs::HP, 1650.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.5), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.65),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.8),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 1850.0), (attrs::RECHARGE_RATE, 380_000.0),
            (attrs::MAX_VELOCITY, 265.0), (attrs::AGILITY, 0.51), (attrs::SIGNATURE_RADIUS, 115.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 3.0),
            (attrs::MAX_TARGET_RANGE, 55_000.0), (attrs::MAX_LOCKED_TARGETS, 7.0),
            (attrs::SCAN_RESOLUTION, 315.0), (attrs::SCAN_RADAR_STRENGTH, 18.0),
            (attrs::DRONE_CAPACITY, 50.0), (attrs::DRONE_BANDWIDTH, 25.0),
        ],
        vec![],
    );

    // 24698: Drake (Caldari Battlecruiser)
    b.add_type(
        24698, "Drake", 419, categories::SHIP, Some(4),
        14_750_000.0, 260_000.0, 450.0, 240.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 7.0), (attrs::MED_SLOTS, 6.0), (attrs::LOW_SLOTS, 4.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 0.0), (attrs::LAUNCHER_SLOTS_LEFT, 6.0),
            (attrs::CPU_OUTPUT, 520.0), (attrs::POWER_OUTPUT, 850.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 5500.0), (attrs::SHIELD_RECHARGE_RATE, 1_500_000.0),
            (attrs::ARMOR_HP, 2800.0), (attrs::HP, 3100.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.5), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.55),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 2500.0), (attrs::RECHARGE_RATE, 550_000.0),
            (attrs::MAX_VELOCITY, 175.0), (attrs::AGILITY, 0.62), (attrs::SIGNATURE_RADIUS, 265.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 2.7),
            (attrs::MAX_TARGET_RANGE, 70_000.0), (attrs::MAX_LOCKED_TARGETS, 7.0),
            (attrs::SCAN_RESOLUTION, 195.0), (attrs::SCAN_GRAVIMETRIC_STRENGTH, 22.0),
            (attrs::DRONE_CAPACITY, 25.0), (attrs::DRONE_BANDWIDTH, 25.0),
        ],
        vec![],
    );

    // 24702: Hurricane (Minmatar Battlecruiser)
    b.add_type(
        24702, "Hurricane", 419, categories::SHIP, Some(4),
        13_100_000.0, 240_000.0, 500.0, 220.0, Some(1), None,
        vec![
            (attrs::HI_SLOTS, 7.0), (attrs::MED_SLOTS, 4.0), (attrs::LOW_SLOTS, 6.0), (attrs::RIG_SLOTS, 3.0),
            (attrs::TURRET_SLOTS_LEFT, 6.0), (attrs::LAUNCHER_SLOTS_LEFT, 2.0),
            (attrs::CPU_OUTPUT, 450.0), (attrs::POWER_OUTPUT, 1320.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 4100.0), (attrs::SHIELD_RECHARGE_RATE, 1_450_000.0),
            (attrs::ARMOR_HP, 3900.0), (attrs::HP, 3400.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 1.0), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.8),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.6), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.4), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.65),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 2200.0), (attrs::RECHARGE_RATE, 510_000.0),
            (attrs::MAX_VELOCITY, 200.0), (attrs::AGILITY, 0.58), (attrs::SIGNATURE_RADIUS, 250.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 2.7),
            (attrs::MAX_TARGET_RANGE, 57_500.0), (attrs::MAX_LOCKED_TARGETS, 7.0),
            (attrs::SCAN_RESOLUTION, 215.0), (attrs::SCAN_LADAR_STRENGTH, 18.0),
            (attrs::DRONE_CAPACITY, 30.0), (attrs::DRONE_BANDWIDTH, 30.0),
        ],
        vec![],
    );

    // 29984: Tengu (Caldari Strategic Cruiser / T3C)
    b.add_type(
        29984, "Tengu", 963, categories::SHIP, Some(4),
        10_500_000.0, 120_000.0, 480.0, 120.0, Some(14), None,
        vec![
            (attrs::HI_SLOTS, 0.0), (attrs::MED_SLOTS, 0.0), (attrs::LOW_SLOTS, 0.0),
            (attrs::RIG_SLOTS, 3.0), (attrs::MAX_SUBSYSTEMS, 4.0),
            (attrs::TURRET_SLOTS_LEFT, 0.0), (attrs::LAUNCHER_SLOTS_LEFT, 0.0),
            (attrs::CPU_OUTPUT, 120.0), (attrs::POWER_OUTPUT, 180.0), (attrs::UPGRADE_CAPACITY, 400.0),
            (attrs::SHIELD_CAPACITY, 1500.0), (attrs::SHIELD_RECHARGE_RATE, 1_100_000.0),
            (attrs::ARMOR_HP, 1100.0), (attrs::HP, 1250.0),
            (attrs::SHIELD_EM_DAMAGE_RESONANCE, 0.85), (attrs::SHIELD_THERMAL_DAMAGE_RESONANCE, 0.6),
            (attrs::SHIELD_KINETIC_DAMAGE_RESONANCE, 0.5), (attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE, 0.5),
            (attrs::ARMOR_EM_DAMAGE_RESONANCE, 0.5), (attrs::ARMOR_THERMAL_DAMAGE_RESONANCE, 0.55),
            (attrs::ARMOR_KINETIC_DAMAGE_RESONANCE, 0.75), (attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE, 0.9),
            (attrs::EM_DAMAGE_RESONANCE, 0.67), (attrs::THERMAL_DAMAGE_RESONANCE, 0.67),
            (attrs::KINETIC_DAMAGE_RESONANCE, 0.67), (attrs::EXPLOSIVE_DAMAGE_RESONANCE, 0.67),
            (attrs::CAPACITOR_CAPACITY, 900.0), (attrs::RECHARGE_RATE, 360_000.0),
            (attrs::MAX_VELOCITY, 235.0), (attrs::AGILITY, 0.52), (attrs::SIGNATURE_RADIUS, 125.0),
            (attrs::BASE_WARP_SPEED, 1.0), (attrs::WARP_SPEED_MULTIPLIER, 3.5),
            (attrs::MAX_TARGET_RANGE, 70_000.0), (attrs::MAX_LOCKED_TARGETS, 7.0),
            (attrs::SCAN_RESOLUTION, 310.0), (attrs::SCAN_GRAVIMETRIC_STRENGTH, 24.0),
            (attrs::DRONE_CAPACITY, 0.0), (attrs::DRONE_BANDWIDTH, 0.0),
        ],
        vec![],
    );

    // --- High-Slot Weapons & Utility ---
    b.add_type(
        486, "200mm AutoCannon I", groups::PROJECTILE_WEAPON, categories::MODULE, Some(9),
        0.0, 5.0, 2.0, 0.0, Some(1), Some(486),
        vec![
            (attrs::META_LEVEL, 0.0), (attrs::CPU, 7.0), (attrs::POWER, 5.0),
            (attrs::DAMAGE_MULTIPLIER, 2.25), (attrs::SPEED, 3000.0),
            (attrs::MAX_RANGE, 1800.0), (attrs::FALLOFF, 6600.0), (attrs::TRACKING_SPEED, 210.0),
            (attrs::CHARGE_SIZE, 1.0), (attrs::CHARGE_GROUP_1, 83.0),
            (attrs::REQUIRED_SKILL_1, 3301.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::TURRET_FITTED, 1018],
    );
    b.add_type(
        2881, "200mm AutoCannon II", groups::PROJECTILE_WEAPON, categories::MODULE, Some(9),
        0.0, 5.0, 2.0, 0.0, Some(2), Some(486),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 8.0), (attrs::POWER, 6.0),
            (attrs::DAMAGE_MULTIPLIER, 2.6), (attrs::SPEED, 2750.0),
            (attrs::MAX_RANGE, 2100.0), (attrs::FALLOFF, 7200.0), (attrs::TRACKING_SPEED, 225.0),
            (attrs::CHARGE_SIZE, 1.0), (attrs::CHARGE_GROUP_1, 83.0),
            (attrs::REQUIRED_SKILL_1, 3301.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::TURRET_FITTED, 1018],
    );
    b.add_type(
        15895, "Republic Fleet 200mm AutoCannon", groups::PROJECTILE_WEAPON, categories::MODULE, Some(9),
        0.0, 5.0, 2.0, 0.0, Some(4), Some(486),
        vec![
            (attrs::META_LEVEL, 8.0), (attrs::CPU, 6.0), (attrs::POWER, 5.0),
            (attrs::DAMAGE_MULTIPLIER, 2.65), (attrs::SPEED, 2700.0),
            (attrs::MAX_RANGE, 2200.0), (attrs::FALLOFF, 7400.0), (attrs::TRACKING_SPEED, 235.0),
            (attrs::CHARGE_SIZE, 1.0), (attrs::CHARGE_GROUP_1, 83.0),
            (attrs::REQUIRED_SKILL_1, 3301.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::TURRET_FITTED, 1018],
    );
    b.add_type(
        2929, "425mm AutoCannon II", groups::PROJECTILE_WEAPON, categories::MODULE, Some(9),
        0.0, 10.0, 5.0, 0.0, Some(2), Some(2929),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 28.0), (attrs::POWER, 110.0),
            (attrs::DAMAGE_MULTIPLIER, 3.75), (attrs::SPEED, 3750.0),
            (attrs::MAX_RANGE, 4800.0), (attrs::FALLOFF, 14_500.0), (attrs::TRACKING_SPEED, 62.0),
            (attrs::CHARGE_SIZE, 2.0), (attrs::CHARGE_GROUP_1, 83.0),
            (attrs::REQUIRED_SKILL_1, 3304.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::TURRET_FITTED, 1018],
    );
    b.add_type(
        3170, "Light Ion Blaster II", groups::HYBRID_WEAPON, categories::MODULE, Some(9),
        0.0, 5.0, 2.0, 0.0, Some(2), Some(3170),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 10.0), (attrs::POWER, 5.0),
            (attrs::DAMAGE_MULTIPLIER, 2.85), (attrs::SPEED, 2600.0), (attrs::CAPACITOR_NEED, 2.2),
            (attrs::MAX_RANGE, 1500.0), (attrs::FALLOFF, 2500.0), (attrs::TRACKING_SPEED, 290.0),
            (attrs::CHARGE_SIZE, 1.0), (attrs::CHARGE_GROUP_1, 85.0),
            (attrs::REQUIRED_SKILL_1, 3302.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::TURRET_FITTED, 1018],
    );
    b.add_type(
        2410, "Rapid Light Missile Launcher II", groups::MISSILE_LAUNCHER_RAPID_LIGHT, categories::MODULE, Some(9),
        0.0, 10.0, 10.0, 0.0, Some(2), Some(2410),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 35.0), (attrs::POWER, 55.0),
            (attrs::SPEED, 4100.0), (attrs::CHARGE_GROUP_1, 384.0),
            (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::LAUNCHER_FITTED, 1018],
    );
    b.add_type(
        2404, "Heavy Missile Launcher II", groups::MISSILE_LAUNCHER_HEAVY, categories::MODULE, Some(9),
        0.0, 10.0, 20.0, 0.0, Some(2), Some(2404),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 42.0), (attrs::POWER, 88.0),
            (attrs::SPEED, 8250.0), (attrs::CHARGE_GROUP_1, 385.0),
            (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::LAUNCHER_FITTED, 1018],
    );
    b.add_type(
        47281, "Heavy Entropic Disintegrator II", groups::PRECURSOR_WEAPON, categories::MODULE, Some(9),
        0.0, 10.0, 5.0, 0.0, Some(2), Some(47281),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 62.0), (attrs::POWER, 380.0),
            (attrs::DAMAGE_MULTIPLIER, 6.2), (attrs::SPEED, 3200.0), (attrs::CAPACITOR_NEED, 28.0),
            (attrs::MAX_RANGE, 21_000.0), (attrs::FALLOFF, 0.0), (attrs::TRACKING_SPEED, 42.0),
            (attrs::CHARGE_SIZE, 2.0), (attrs::CHARGE_GROUP_1, 1989.0),
            (attrs::REQUIRED_SKILL_1, 47870.0),
            (attrs::DAMAGE_MULTIPLIER_BONUS_PER_CYCLE, 0.06),
            (attrs::DAMAGE_MULTIPLIER_BONUS_MAX, 1.50),
            (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, effects::TURRET_FITTED, 1018],
    );
    b.add_type(
        12265, "Small Energy Neutralizer II", 71, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(12265),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 20.0), (attrs::POWER, 10.0),
            (attrs::CAPACITOR_NEED, 40.0), (attrs::DURATION, 6000.0), (attrs::MAX_RANGE, 6000.0),
        ],
        vec![effects::HI_POWER, effects::ONLINE, 1026],
    );

    // --- Charges ---
    b.add_type(21898, "Republic Fleet EMP S", 83, categories::CHARGE, Some(11), 0.0, 0.0025, 0.0, 0.0, Some(4), None,
        vec![(attrs::CHARGE_SIZE, 1.0), (attrs::EM_DAMAGE, 10.35), (attrs::KINETIC_DAMAGE, 1.15), (attrs::EXPLOSIVE_DAMAGE, 2.3)], vec![]);
    b.add_type(12612, "Barrage S", 83, categories::CHARGE, Some(11), 0.0, 0.0025, 0.0, 0.0, Some(2), None,
        vec![(attrs::CHARGE_SIZE, 1.0), (attrs::KINETIC_DAMAGE, 5.0), (attrs::EXPLOSIVE_DAMAGE, 6.0)], vec![]);
    b.add_type(12614, "Hail S", 83, categories::CHARGE, Some(11), 0.0, 0.0025, 0.0, 0.0, Some(2), None,
        vec![(attrs::CHARGE_SIZE, 1.0), (attrs::KINETIC_DAMAGE, 3.3), (attrs::EXPLOSIVE_DAMAGE, 12.1)], vec![]);
    b.add_type(21922, "Republic Fleet Fusion M", 83, categories::CHARGE, Some(11), 0.0, 0.0125, 0.0, 0.0, Some(4), None,
        vec![(attrs::CHARGE_SIZE, 2.0), (attrs::KINETIC_DAMAGE, 4.6), (attrs::EXPLOSIVE_DAMAGE, 23.0)], vec![]);
    b.add_type(12779, "Barrage M", 83, categories::CHARGE, Some(11), 0.0, 0.0125, 0.0, 0.0, Some(2), None,
        vec![(attrs::CHARGE_SIZE, 2.0), (attrs::KINETIC_DAMAGE, 10.0), (attrs::EXPLOSIVE_DAMAGE, 12.0)], vec![]);
    b.add_type(12625, "Void S", 85, categories::CHARGE, Some(11), 0.0, 0.0025, 0.0, 0.0, Some(2), None,
        vec![(attrs::CHARGE_SIZE, 1.0), (attrs::THERMAL_DAMAGE, 7.7), (attrs::KINETIC_DAMAGE, 7.7)], vec![]);
    b.add_type(12627, "Null S", 85, categories::CHARGE, Some(11), 0.0, 0.0025, 0.0, 0.0, Some(2), None,
        vec![(attrs::CHARGE_SIZE, 1.0), (attrs::THERMAL_DAMAGE, 6.0), (attrs::KINETIC_DAMAGE, 5.0)], vec![]);
    b.add_type(27361, "Caldari Navy Scourge Light Missile", 384, categories::CHARGE, Some(11), 0.0, 0.015, 0.0, 0.0, Some(4), None,
        vec![(attrs::KINETIC_DAMAGE, 109.0)], vec![]);
    b.add_type(2629, "Scourge Fury Light Missile", 384, categories::CHARGE, Some(11), 0.0, 0.015, 0.0, 0.0, Some(2), None,
        vec![(attrs::KINETIC_DAMAGE, 125.0)], vec![]);
    b.add_type(2621, "Scourge Fury Heavy Missile", 385, categories::CHARGE, Some(11), 0.0, 0.03, 0.0, 0.0, Some(2), None,
        vec![(attrs::KINETIC_DAMAGE, 245.0)], vec![]);
    b.add_type(47911, "Occult M", 1989, categories::CHARGE, Some(11), 0.0, 0.0125, 0.0, 0.0, Some(2), None,
        vec![(attrs::CHARGE_SIZE, 2.0), (attrs::THERMAL_DAMAGE, 38.0), (attrs::EXPLOSIVE_DAMAGE, 22.0)], vec![]);
    b.add_type(47910, "Mystic M", 1989, categories::CHARGE, Some(11), 0.0, 0.0125, 0.0, 0.0, Some(2), None,
        vec![(attrs::CHARGE_SIZE, 2.0), (attrs::THERMAL_DAMAGE, 25.0), (attrs::EXPLOSIVE_DAMAGE, 15.0)], vec![]);

    // --- Mid-Slot Modules ---
    b.add_type(
        5975, "1MN Afterburner II", 46, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(5975),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 18.0), (attrs::POWER, 12.0),
            (attrs::CAPACITOR_NEED, 20.0), (attrs::DURATION, 10_000.0),
            (attrs::SPEED_FACTOR, 135.0), (ATTR_SPEED_BOOST_FACTOR, 1_500_000.0),
            (attrs::MASS_ADDITION, 500_000.0), (attrs::SIGNATURE_RADIUS_BONUS, 0.0),
            (attrs::OVERLOAD_SPEED_FACTOR_BONUS, 50.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1016, 1017],
    );
    b.add_type(
        5973, "5MN Y-T8 Compact Microwarpdrive", 46, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(1), Some(5973),
        vec![
            (attrs::META_LEVEL, 1.0), (attrs::CPU, 18.0), (attrs::POWER, 14.0),
            (attrs::CAPACITOR_NEED, 55.0), (attrs::DURATION, 10_000.0),
            (attrs::SPEED_FACTOR, 500.0), (ATTR_SPEED_BOOST_FACTOR, 1_500_000.0),
            (attrs::MASS_ADDITION, 500_000.0), (attrs::SIGNATURE_RADIUS_BONUS, 500.0),
            (attrs::OVERLOAD_SPEED_FACTOR_BONUS, 50.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1016, 1017],
    );
    b.add_type(
        5945, "50MN Y-T8 Compact Microwarpdrive", 46, categories::MODULE, Some(9),
        0.0, 10.0, 0.0, 0.0, Some(1), Some(5945),
        vec![
            (attrs::META_LEVEL, 1.0), (attrs::CPU, 40.0), (attrs::POWER, 135.0),
            (attrs::CAPACITOR_NEED, 195.0), (attrs::DURATION, 10_000.0),
            (attrs::SPEED_FACTOR, 500.0), (ATTR_SPEED_BOOST_FACTOR, 15_000_000.0),
            (attrs::MASS_ADDITION, 5_000_000.0), (attrs::SIGNATURE_RADIUS_BONUS, 500.0),
            (attrs::OVERLOAD_SPEED_FACTOR_BONUS, 50.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1016, 1017],
    );
    b.add_type(
        3831, "Medium Shield Extender II", 38, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(3831),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 38.0),
            (ATTR_SHIELD_CAPACITY_BONUS, 1100.0), (attrs::SIGNATURE_RADIUS_BONUS, 8.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1001],
    );
    b.add_type(
        3841, "Large Shield Extender II", 38, categories::MODULE, Some(9),
        0.0, 10.0, 0.0, 0.0, Some(2), Some(3841),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 45.0), (attrs::POWER, 110.0),
            (ATTR_SHIELD_CAPACITY_BONUS, 2300.0), (attrs::SIGNATURE_RADIUS_BONUS, 15.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1001],
    );
    b.add_type(
        2281, "Multispectrum Shield Hardener II", 77, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(2281),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 36.0), (attrs::POWER, 1.0),
            (attrs::CAPACITOR_NEED, 36.0), (attrs::DURATION, 12_000.0),
            (ATTR_SHIELD_EM_RES_BONUS, -30.0), (ATTR_SHIELD_THM_RES_BONUS, -30.0),
            (ATTR_SHIELD_KIN_RES_BONUS, -30.0), (ATTR_SHIELD_EXP_RES_BONUS, -30.0),
            (attrs::OVERLOAD_HARDENING_BONUS, 15.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1002, 1003],
    );
    b.add_type(
        10838, "Medium Shield Booster II", 40, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(10838),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 25.0), (attrs::POWER, 30.0),
            (attrs::CAPACITOR_NEED, 80.0), (attrs::DURATION, 3000.0),
            (attrs::SHIELD_BONUS, 96.0),
            (attrs::OVERLOAD_SHIELD_BONUS, 20.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1026, 1019],
    );
    b.add_type(
        10842, "Large Shield Booster II", 40, categories::MODULE, Some(9),
        0.0, 10.0, 0.0, 0.0, Some(2), Some(10842),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 45.0), (attrs::POWER, 115.0),
            (attrs::CAPACITOR_NEED, 160.0), (attrs::DURATION, 4000.0),
            (attrs::SHIELD_BONUS, 210.0),
            (attrs::OVERLOAD_SHIELD_BONUS, 20.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1026, 1019],
    );
    b.add_type(
        3242, "Warp Scrambler II", 52, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(3242),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 1.0),
            (attrs::CAPACITOR_NEED, 5.0), (attrs::DURATION, 5000.0), (attrs::MAX_RANGE, 9000.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1026],
    );
    b.add_type(
        3244, "Warp Disruptor II", 52, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(3244),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 1.0),
            (attrs::CAPACITOR_NEED, 20.0), (attrs::DURATION, 5000.0), (attrs::MAX_RANGE, 24_000.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1026],
    );
    b.add_type(
        527, "Stasis Webifier II", 65, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(527),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 1.0),
            (attrs::CAPACITOR_NEED, 5.0), (attrs::DURATION, 5000.0), (attrs::MAX_RANGE, 10_000.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1026],
    );
    b.add_type(
        2032, "Cap Recharger II", 61, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(2032),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 15.0), (attrs::POWER, 1.0),
            (ATTR_CAP_RECHARGE_BONUS_PCT, -20.0),
        ],
        vec![effects::MED_POWER, effects::ONLINE, 1012],
    );

    // Module introduced ONLY in Revenant 22.02 (to verify missing-type graceful degradation on Equinox 22.01!)
    if is_revenant {
        b.add_type(
            85001, "Thukker Compact Shield Extender", 38, categories::MODULE, Some(9),
            0.0, 10.0, 0.0, 0.0, Some(4), Some(3841),
            vec![
                (attrs::META_LEVEL, 8.0), (attrs::CPU, 36.0), (attrs::POWER, 92.0),
                (ATTR_SHIELD_CAPACITY_BONUS, 2550.0), (attrs::SIGNATURE_RADIUS_BONUS, 13.0),
            ],
            vec![effects::MED_POWER, effects::ONLINE, 1001],
        );
    }

    // --- Low-Slot Modules ---
    let gyro_dmg_bonus = if is_revenant { 10.5 } else { 10.0 };

    b.add_type(
        2048, "Damage Control II", 60, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(2048),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 1.0),
            (ATTR_SHIELD_EM_RES_BONUS, -12.5), (ATTR_SHIELD_THM_RES_BONUS, -12.5),
            (ATTR_SHIELD_KIN_RES_BONUS, -12.5), (ATTR_SHIELD_EXP_RES_BONUS, -12.5),
            (ATTR_ARMOR_EM_RES_BONUS, -15.0), (ATTR_ARMOR_THM_RES_BONUS, -15.0),
            (ATTR_ARMOR_KIN_RES_BONUS, -15.0), (ATTR_ARMOR_EXP_RES_BONUS, -15.0),
            (ATTR_HULL_EM_RES_BONUS, -40.0), (ATTR_HULL_THM_RES_BONUS, -40.0),
            (ATTR_HULL_KIN_RES_BONUS, -40.0), (ATTR_HULL_EXP_RES_BONUS, -40.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1004],
    );
    b.add_type(
        519, "Gyrostabilizer II", 59, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(519),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 1.0),
            (ATTR_DAMAGE_MULT_BONUS_PCT, gyro_dmg_bonus), (ATTR_ROF_BONUS_PCT, -10.5),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1007],
    );
    b.add_type(
        10190, "Magnetic Field Stabilizer II", 302, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(10190),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 1.0),
            (ATTR_DAMAGE_MULT_BONUS_PCT, 10.0), (ATTR_ROF_BONUS_PCT, -10.5),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1008],
    );
    b.add_type(
        22291, "Ballistic Control System II", 367, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(22291),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 40.0), (attrs::POWER, 1.0),
            (ATTR_DAMAGE_MULT_BONUS_PCT, 10.0), (ATTR_ROF_BONUS_PCT, -10.5),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1009],
    );
    b.add_type(
        33844, "Drone Damage Amplifier II", 645, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(33844),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 36.0), (attrs::POWER, 1.0),
            (ATTR_DRONE_DMG_BONUS_PCT, 20.5),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1010],
    );
    b.add_type(
        47908, "Entropic Radiation Sink II", 1996, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(47908),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 35.0), (attrs::POWER, 1.0),
            (ATTR_DAMAGE_MULT_BONUS_PCT, 10.5), (ATTR_ROF_BONUS_PCT, -10.5),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1011],
    );
    b.add_type(
        20353, "400mm Steel Plates II", 329, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(20353),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 20.0), (attrs::POWER, 16.0),
            (ATTR_ARMOR_HP_BONUS, 1300.0), (attrs::MASS_ADDITION, 150_000.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1005],
    );
    b.add_type(
        20351, "1600mm Steel Plates II", 329, categories::MODULE, Some(9),
        0.0, 10.0, 0.0, 0.0, Some(2), Some(20351),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 38.0), (attrs::POWER, 260.0),
            (ATTR_ARMOR_HP_BONUS, 4800.0), (attrs::MASS_ADDITION, 2_500_000.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1005],
    );
    b.add_type(
        11269, "Multispectrum Energized Membrane II", 328, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(11269),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 36.0), (attrs::POWER, 1.0),
            (ATTR_ARMOR_EM_RES_BONUS, -20.0), (ATTR_ARMOR_THM_RES_BONUS, -20.0),
            (ATTR_ARMOR_KIN_RES_BONUS, -20.0), (ATTR_ARMOR_EXP_RES_BONUS, -20.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1006],
    );
    b.add_type(
        4405, "Reactive Armor Hardener", groups::REACTIVE_ARMOR_HARDENER, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(1), Some(4405),
        vec![
            (attrs::META_LEVEL, 0.0), (attrs::CPU, 36.0), (attrs::POWER, 1.0),
            (attrs::CAPACITOR_NEED, 30.0), (attrs::DURATION, 6000.0),
            (attrs::RESISTANCE_SHIFT_AMOUNT, 6.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, effects::ADAPTIVE_ARMOR_HARDENER],
    );
    b.add_type(
        3520, "Small Armor Repairer II", 62, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(3520),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 15.0), (attrs::POWER, 6.0),
            (attrs::CAPACITOR_NEED, 40.0), (attrs::DURATION, 4500.0),
            (attrs::ARMOR_DAMAGE_AMOUNT, 88.0),
            (attrs::OVERLOAD_ARMOR_DAMAGE_AMOUNT, 15.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1026, 1020],
    );
    b.add_type(
        3530, "Medium Armor Repairer II", 62, categories::MODULE, Some(9),
        0.0, 10.0, 0.0, 0.0, Some(2), Some(3530),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 30.0), (attrs::POWER, 80.0),
            (attrs::CAPACITOR_NEED, 160.0), (attrs::DURATION, 6000.0),
            (attrs::ARMOR_DAMAGE_AMOUNT, 320.0),
            (attrs::OVERLOAD_ARMOR_DAMAGE_AMOUNT, 15.0), (attrs::OVERLOAD_ROF_BONUS, -15.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1026, 1020],
    );
    b.add_type(
        2605, "Nanofiber Internal Structure II", 762, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(2605),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 10.0), (attrs::POWER, 1.0),
            (ATTR_AGILITY_BONUS_PCT, -16.5), (ATTR_VELOCITY_BONUS_PCT, 9.5),
            (ATTR_HULL_HP_BONUS_PCT, -12.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1013],
    );
    b.add_type(
        1405, "Power Diagnostic System II", 765, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(1405),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 12.0), (attrs::POWER, 1.0),
            (ATTR_POWER_OUTPUT_BONUS_PCT, 6.0), (ATTR_SHIELD_CAPACITY_BONUS_PCT, 5.0),
            (ATTR_CAP_CAPACITY_BONUS_PCT, 5.0), (ATTR_CAP_RECHARGE_BONUS_PCT, -7.5),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1014],
    );
    b.add_type(
        1407, "Co-Processor II", 285, categories::MODULE, Some(9),
        0.0, 5.0, 0.0, 0.0, Some(2), Some(1407),
        vec![
            (attrs::META_LEVEL, 5.0), (attrs::CPU, 0.0), (attrs::POWER, 1.0),
            (ATTR_CPU_OUTPUT_BONUS_PCT, 10.0),
        ],
        vec![effects::LO_POWER, effects::ONLINE, 1015],
    );

    // --- Rigs ---
    b.add_type(
        31718, "Small Core Defense Field Extender I", groups::RIG_SHIELD, categories::MODULE, Some(1111),
        0.0, 5.0, 0.0, 0.0, Some(1), Some(31718),
        vec![(attrs::UPGRADE_COST, 50.0), (ATTR_SHIELD_CAPACITY_BONUS_PCT, 15.0), (attrs::SIGNATURE_RADIUS_BONUS, 10.0)],
        vec![effects::RIG_SLOT, 1021],
    );
    b.add_type(
        31724, "Medium Core Defense Field Extender I", groups::RIG_SHIELD, categories::MODULE, Some(1111),
        0.0, 10.0, 0.0, 0.0, Some(1), Some(31724),
        vec![(attrs::UPGRADE_COST, 50.0), (ATTR_SHIELD_CAPACITY_BONUS_PCT, 15.0), (attrs::SIGNATURE_RADIUS_BONUS, 10.0)],
        vec![effects::RIG_SLOT, 1021],
    );
    b.add_type(
        31059, "Small Trimark Armor Pump I", groups::RIG_ARMOR, categories::MODULE, Some(1111),
        0.0, 5.0, 0.0, 0.0, Some(1), Some(31059),
        vec![(attrs::UPGRADE_COST, 50.0), (ATTR_ARMOR_HP_BONUS_PERCENT, 15.0), (ATTR_VELOCITY_BONUS_PCT, -10.0)],
        vec![effects::RIG_SLOT, 1022],
    );
    b.add_type(
        31065, "Medium Trimark Armor Pump I", groups::RIG_ARMOR, categories::MODULE, Some(1111),
        0.0, 10.0, 0.0, 0.0, Some(1), Some(31065),
        vec![(attrs::UPGRADE_COST, 50.0), (ATTR_ARMOR_HP_BONUS_PERCENT, 15.0), (ATTR_VELOCITY_BONUS_PCT, -10.0)],
        vec![effects::RIG_SLOT, 1022],
    );
    b.add_type(
        31177, "Small Auxiliary Thrusters I", groups::RIG_NAVIGATION, categories::MODULE, Some(1111),
        0.0, 5.0, 0.0, 0.0, Some(1), Some(31177),
        vec![(attrs::UPGRADE_COST, 100.0), (ATTR_VELOCITY_BONUS_PCT, 10.0)],
        vec![effects::RIG_SLOT, 1023],
    );
    b.add_type(
        31620, "Small Projectile Burst Aerator I", groups::RIG_PROJECTILE, categories::MODULE, Some(1111),
        0.0, 5.0, 0.0, 0.0, Some(1), Some(31620),
        vec![(attrs::UPGRADE_COST, 150.0), (ATTR_ROF_BONUS_PCT, -10.0)],
        vec![effects::RIG_SLOT, 1024],
    );
    b.add_type(
        31378, "Medium Semiconductor Memory Cell I", groups::RIG_ENGINEERING, categories::MODULE, Some(1111),
        0.0, 10.0, 0.0, 0.0, Some(1), Some(31378),
        vec![(attrs::UPGRADE_COST, 100.0), (ATTR_CAP_CAPACITY_BONUS_PCT, 15.0)],
        vec![effects::RIG_SLOT, 1025],
    );

    // --- Tengu Subsystems ---
    b.add_type(
        45601, "Tengu Core - Augmented Graviton Reactor", 958, categories::SUBSYSTEM, Some(1112),
        0.0, 40.0, 0.0, 0.0, Some(14), None,
        vec![
            (ATTR_SUBSYSTEM_HI_MOD, 0.0), (ATTR_SUBSYSTEM_MED_MOD, 2.0), (ATTR_SUBSYSTEM_LOW_MOD, 1.0),
            (attrs::CPU_OUTPUT, 120.0), (attrs::POWER_OUTPUT, 260.0), (attrs::CAPACITOR_CAPACITY, 950.0),
        ],
        vec![effects::SUBSYSTEM, 1040],
    );
    b.add_type(
        45590, "Tengu Defensive - Amplification Node", 954, categories::SUBSYSTEM, Some(1112),
        0.0, 40.0, 0.0, 0.0, Some(14), None,
        vec![
            (ATTR_SUBSYSTEM_HI_MOD, 0.0), (ATTR_SUBSYSTEM_MED_MOD, 3.0), (ATTR_SUBSYSTEM_LOW_MOD, 1.0),
            (attrs::CPU_OUTPUT, 140.0), (attrs::POWER_OUTPUT, 220.0), (ATTR_SHIELD_CAPACITY_BONUS, 2200.0),
        ],
        vec![effects::SUBSYSTEM, 1040],
    );
    b.add_type(
        45610, "Tengu Offensive - Accelerated Ejection Bay", 956, categories::SUBSYSTEM, Some(1112),
        0.0, 40.0, 0.0, 0.0, Some(14), None,
        vec![
            (ATTR_SUBSYSTEM_HI_MOD, 6.0), (ATTR_SUBSYSTEM_MED_MOD, 1.0), (ATTR_SUBSYSTEM_LOW_MOD, 1.0),
            (ATTR_SUBSYSTEM_LAUNCHER_MOD, 6.0),
            (attrs::CPU_OUTPUT, 180.0), (attrs::POWER_OUTPUT, 310.0),
        ],
        vec![effects::SUBSYSTEM, 1040],
    );
    b.add_type(
        45622, "Tengu Propulsion - Fuel Catalyst", 957, categories::SUBSYSTEM, Some(1112),
        0.0, 40.0, 0.0, 0.0, Some(14), None,
        vec![
            (ATTR_SUBSYSTEM_HI_MOD, 0.0), (ATTR_SUBSYSTEM_MED_MOD, 1.0), (ATTR_SUBSYSTEM_LOW_MOD, 1.0),
            (attrs::CPU_OUTPUT, 80.0), (attrs::POWER_OUTPUT, 110.0), (ATTR_VELOCITY_BONUS_PCT, 15.0),
        ],
        vec![effects::SUBSYSTEM, 1040],
    );

    // --- Drones ---
    b.add_type(
        2456, "Hobgoblin II", 100, categories::DRONE, Some(157),
        0.0, 5.0, 0.0, 0.0, Some(2), None,
        vec![(attrs::DRONE_BANDWIDTH_USED, 5.0), (attrs::THERMAL_DAMAGE, 32.0), (attrs::DAMAGE_MULTIPLIER, 1.92), (attrs::SPEED, 4000.0)],
        vec![],
    );
    b.add_type(
        2488, "Warrior II", 100, categories::DRONE, Some(157),
        0.0, 5.0, 0.0, 0.0, Some(2), None,
        vec![(attrs::DRONE_BANDWIDTH_USED, 5.0), (attrs::EXPLOSIVE_DAMAGE, 24.0), (attrs::DAMAGE_MULTIPLIER, 1.92), (attrs::SPEED, 4000.0)],
        vec![],
    );
    b.add_type(
        2185, "Hammerhead II", 100, categories::DRONE, Some(157),
        0.0, 10.0, 0.0, 0.0, Some(2), None,
        vec![(attrs::DRONE_BANDWIDTH_USED, 10.0), (attrs::THERMAL_DAMAGE, 56.0), (attrs::DAMAGE_MULTIPLIER, 1.92), (attrs::SPEED, 4000.0)],
        vec![],
    );
    b.add_type(
        2446, "Ogre II", 100, categories::DRONE, Some(157),
        0.0, 25.0, 0.0, 0.0, Some(2), None,
        vec![(attrs::DRONE_BANDWIDTH_USED, 25.0), (attrs::THERMAL_DAMAGE, 104.0), (attrs::DAMAGE_MULTIPLIER, 1.92), (attrs::SPEED, 4000.0)],
        vec![],
    );

    // --- Implants & Boosters ---
    b.add_type(
        20499, "Zor's Custom Navigation Hyper-Link", 300, categories::IMPLANT, Some(24),
        0.0, 1.0, 0.0, 0.0, Some(1), None,
        vec![(attrs::IMPLANTNESS, 6.0), (ATTR_VELOCITY_BONUS_PCT, 5.0)],
        vec![1030],
    );
    b.add_type(
        13255, "Eifyr and Co. 'Gunslinger' Surgical Strike SS-903", 300, categories::IMPLANT, Some(24),
        0.0, 1.0, 0.0, 0.0, Some(1), None,
        vec![(attrs::IMPLANTNESS, 9.0), (ATTR_DAMAGE_MULT_BONUS_PCT, 3.0)],
        vec![1031],
    );
    b.add_type(
        13209, "Zainou 'Gnome' Shield Management SM-703", 300, categories::IMPLANT, Some(24),
        0.0, 1.0, 0.0, 0.0, Some(1), None,
        vec![(attrs::IMPLANTNESS, 7.0), (ATTR_SHIELD_CAPACITY_BONUS_PCT, 3.0)],
        vec![1032],
    );
    b.add_type(
        9947, "Standard Blue Pill Booster", groups::BOOSTER, categories::IMPLANT, Some(24),
        0.0, 1.0, 0.0, 0.0, Some(1), None,
        vec![(attrs::BOOSTERNESS, 1.0), (ATTR_SHIELD_BOOST_BONUS_PCT, 20.0)],
        vec![1033],
    );
    b.add_type(
        9944, "Standard Exile Booster", groups::BOOSTER, categories::IMPLANT, Some(24),
        0.0, 1.0, 0.0, 0.0, Some(1), None,
        vec![(attrs::BOOSTERNESS, 1.0), (ATTR_ARMOR_REP_BONUS_PCT, 20.0)],
        vec![1034],
    );

    b
}

/// Build sample SDE v1 ("Equinox 22.01", build 2548210).
pub fn build_sample_sde_equinox() -> SdeBundle {
    let b = build_common(false);
    SdeBundle {
        format_version: SDE_BUNDLE_FORMAT_VERSION,
        build: 2548210,
        label: "Equinox 22.01".to_string(),
        release_date: "2024-06-11".to_string(),
        numeric: b.numeric,
        strings: b.strings,
    }
}

/// Build sample SDE v2 ("Revenant 22.02", build 2710450) with realistic patch balance updates
/// and an additional module (`Thukker Compact Shield Extender`) absent in Equinox 22.01.
pub fn build_sample_sde_revenant() -> SdeBundle {
    let b = build_common(true);
    SdeBundle {
        format_version: SDE_BUNDLE_FORMAT_VERSION,
        build: 2710450,
        label: "Revenant 22.02".to_string(),
        release_date: "2024-11-12".to_string(),
        numeric: b.numeric,
        strings: b.strings,
    }
}
