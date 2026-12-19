//! Standard EVE Online SDE category, group, attribute, and effect IDs.

/// Fitting-relevant EVE SDE category IDs retained by `eve-sde-compiler`.
pub mod categories {
    pub const SHIP: u32 = 6;
    pub const MODULE: u32 = 7;
    pub const CHARGE: u32 = 8;
    pub const SKILL: u32 = 16;
    pub const DRONE: u32 = 18;
    pub const IMPLANT: u32 = 20;
    pub const DEPLOYABLE: u32 = 22;
    pub const SUBSYSTEM: u32 = 32;
    pub const FIGHTER: u32 = 87;

    /// Categories retained during aggressive SDE stripping.
    pub const FITTING_CATEGORIES: &[u32] = &[
        SHIP, MODULE, CHARGE, SKILL, DRONE, IMPLANT, DEPLOYABLE, SUBSYSTEM, FIGHTER,
    ];

    /// Categories exempt from EVE stacking penalties when sourcing modifiers.
    pub const STACKING_EXEMPT_CATEGORIES: &[u32] = &[SHIP, CHARGE, SKILL, IMPLANT, SUBSYSTEM];
}

/// Notable EVE SDE group IDs.
pub mod groups {
    pub const BOOSTER: u32 = 303;
    pub const RIG_ARMOR: u32 = 773;
    pub const RIG_SHIELD: u32 = 774;
    pub const RIG_ENGINEERING: u32 = 781;
    pub const RIG_NAVIGATION: u32 = 782;
    pub const RIG_PROJECTILE: u32 = 776;
    pub const RIG_ENERGY: u32 = 775;
    pub const RIG_HYBRID: u32 = 777;
    pub const RIG_MISSILE: u32 = 779;
    pub const RIG_DRONE: u32 = 778;
    pub const ENERGY_WEAPON: u32 = 53;
    pub const PROJECTILE_WEAPON: u32 = 55;
    pub const HYBRID_WEAPON: u32 = 74;
    pub const PRECURSOR_WEAPON: u32 = 1986;
    pub const MISSILE_LAUNCHER_LIGHT: u32 = 509;
    pub const MISSILE_LAUNCHER_HEAVY: u32 = 510;
    pub const MISSILE_LAUNCHER_RAPID_LIGHT: u32 = 511;
    pub const MISSILE_LAUNCHER_HEAVY_ASSAULT: u32 = 771;
    pub const MISSILE_LAUNCHER_CRUISE: u32 = 506;
    pub const MISSILE_LAUNCHER_TORPEDO: u32 = 508;
    pub const MISSILE_LAUNCHER_ROCKET: u32 = 507;
    pub const REACTIVE_ARMOR_HARDENER: u32 = 1150;
    pub const STRATEGIC_CRUISER: u32 = 963;
    pub const SMARTBOMB: u32 = 72;
    pub const PROPULSION_MODULE: u32 = 46;
    pub const CLOAKING_DEVICE: u32 = 330;
    pub const COMMAND_BURST: u32 = 1770;
    pub const WARP_SCRAMBLER: u32 = 52;
    pub const STASIS_WEB: u32 = 65;
    pub const WARP_DISRUPT_FIELD_GENERATOR: u32 = 899;
    pub const STASIS_GRAPPLER: u32 = 1672;
    pub const TARGET_PAINTER: u32 = 379;
    pub const MINING_CRYSTAL: u32 = 482;
    pub const MERCOXIT_MINING_CRYSTAL: u32 = 663;
}

/// Well-known EVE Dogma Attribute IDs (CCP SDE IDs).
pub mod attrs {
    // Physical & Navigation
    pub const MASS: u32 = 4;
    pub const CAPACITY: u32 = 38;
    pub const MAX_VELOCITY: u32 = 37;
    pub const AGILITY: u32 = 70;
    pub const SIGNATURE_RADIUS: u32 = 552;
    pub const WARP_SPEED_MULTIPLIER: u32 = 600;
    pub const BASE_WARP_SPEED: u32 = 1281;
    pub const SPEED_FACTOR: u32 = 20;
    pub const MASS_ADDITION: u32 = 796;
    pub const SIGNATURE_RADIUS_BONUS: u32 = 554;

    // Fitting Resources & Slots
    pub const POWER_OUTPUT: u32 = 11;
    pub const LOW_SLOTS: u32 = 12;
    pub const MED_SLOTS: u32 = 13;
    pub const HI_SLOTS: u32 = 14;
    pub const POWER: u32 = 30;
    pub const CPU_OUTPUT: u32 = 48;
    pub const CPU: u32 = 50;
    pub const LAUNCHER_SLOTS_LEFT: u32 = 101;
    pub const TURRET_SLOTS_LEFT: u32 = 102;
    pub const UPGRADE_CAPACITY: u32 = 1132;
    pub const RIG_SLOTS: u32 = 1137;
    pub const UPGRADE_COST: u32 = 1153;
    pub const RIG_SIZE: u32 = 1547;
    pub const MAX_GROUP_ACTIVE: u32 = 763;
    pub const MAX_GROUP_FITTED: u32 = 1544;
    pub const MAX_SUBSYSTEMS: u32 = 1367;
    pub const SUBSYSTEM_SLOT: u32 = 1366;
    pub const TURRET_HARDPOINT_MODIFIER: u32 = 1368;
    pub const LAUNCHER_HARDPOINT_MODIFIER: u32 = 1369;
    pub const HI_SLOT_MODIFIER: u32 = 1374;
    pub const MED_SLOT_MODIFIER: u32 = 1375;
    pub const LOW_SLOT_MODIFIER: u32 = 1376;
    pub const FITS_TO_SHIP_TYPE: u32 = 1380;
    pub const META_LEVEL: u32 = 633;

    // Capacitor
    pub const CAPACITOR_NEED: u32 = 6;
    pub const RECHARGE_RATE: u32 = 55;
    pub const CAPACITOR_CAPACITY: u32 = 482;
    pub const POWER_TRANSFER_AMOUNT: u32 = 90;
    pub const CAPACITOR_BONUS: u32 = 67;

    // Defense HP & Recharge
    pub const HP: u32 = 9; // Hull / Structure HP
    pub const SHIELD_CAPACITY: u32 = 263;
    pub const ARMOR_HP: u32 = 265;
    pub const SHIELD_RECHARGE_RATE: u32 = 479;
    pub const SHIELD_BONUS: u32 = 68;
    pub const STRUCTURE_DAMAGE_AMOUNT: u32 = 83;
    pub const ARMOR_DAMAGE_AMOUNT: u32 = 84;

    // Resistances (Resonance: 1.0 = 0% resist, 0.0 = 100% resist)
    pub const KINETIC_DAMAGE_RESONANCE: u32 = 109;
    pub const THERMAL_DAMAGE_RESONANCE: u32 = 110;
    pub const EXPLOSIVE_DAMAGE_RESONANCE: u32 = 111;
    pub const EM_DAMAGE_RESONANCE: u32 = 113;

    pub const ARMOR_EM_DAMAGE_RESONANCE: u32 = 267;
    pub const ARMOR_EXPLOSIVE_DAMAGE_RESONANCE: u32 = 268;
    pub const ARMOR_KINETIC_DAMAGE_RESONANCE: u32 = 269;
    pub const ARMOR_THERMAL_DAMAGE_RESONANCE: u32 = 270;

    pub const SHIELD_EM_DAMAGE_RESONANCE: u32 = 271;
    pub const SHIELD_EXPLOSIVE_DAMAGE_RESONANCE: u32 = 272;
    pub const SHIELD_KINETIC_DAMAGE_RESONANCE: u32 = 273;
    pub const SHIELD_THERMAL_DAMAGE_RESONANCE: u32 = 274;

    // Resistance bonus attributes on modules (negative percentage applied to resonance)
    pub const EM_DAMAGE_RESISTANCE_BONUS: u32 = 984;
    pub const EXPLOSIVE_DAMAGE_RESISTANCE_BONUS: u32 = 985;
    pub const KINETIC_DAMAGE_RESISTANCE_BONUS: u32 = 986;
    pub const THERMAL_DAMAGE_RESISTANCE_BONUS: u32 = 987;

    // Reactive Armor Hardener
    pub const RESISTANCE_SHIFT_AMOUNT: u32 = 1849;

    // Offense
    pub const SPEED: u32 = 51; // Rate of fire in ms
    pub const MAX_RANGE: u32 = 54; // Optimal range in m
    pub const DAMAGE_MULTIPLIER: u32 = 64;
    pub const DURATION: u32 = 73; // Cycle time in ms
    pub const EMP_FIELD_RANGE: u32 = 99; // Smartbomb range in m
    pub const WARP_SCRAMBLE_RANGE: u32 = 103; // HIC bubble / warp disruption field range in m
    pub const WARP_SCRAMBLE_STRENGTH: u32 = 105; // Warp disruptor / scrambler strength
    pub const ACTIVATION_BLOCKED_STRENGTH: u32 = 1350; // Scrambler MWD shutoff flag
    pub const DISALLOW_MJD: u32 = 1470; // Scrambler MJD shutoff flag
    pub const EM_DAMAGE: u32 = 114;
    pub const EXPLOSIVE_DAMAGE: u32 = 116;
    pub const KINETIC_DAMAGE: u32 = 117;
    pub const THERMAL_DAMAGE: u32 = 118;
    pub const WEAPON_RANGE_MULTIPLIER: u32 = 120;
    pub const FALLOFF: u32 = 158;
    pub const TRACKING_SPEED: u32 = 160;
    pub const SPEED_MULTIPLIER: u32 = 204; // Weapon ROF multiplier on BCS/Gyrostab/MagStab/Heat Sink
    pub const MISSILE_DAMAGE_MULTIPLIER: u32 = 212; // Char-level missile damage multiplier (modified by BCS)
    pub const EXPLOSION_DELAY: u32 = 281; // Missile flight time in ms
    pub const DAMAGE_MULTIPLIER_BONUS: u32 = 292; // Skill/booster damage % bonus
    pub const ROF_BONUS: u32 = 293; // Skill ROF % bonus
    pub const CLOAKING_TARGETING_DELAY: u32 = 560; // Cloak targeting delay in ms
    pub const CLOAKING_TARGETING_DELAY_BONUS: u32 = 619; // Cloaking skill delay % bonus
    pub const AOE_VELOCITY: u32 = 653; // Missile explosion velocity in m/s
    pub const AOE_CLOUD_SIZE: u32 = 654; // Missile explosion radius in m
    pub const AOE_DAMAGE_REDUCTION_FACTOR: u32 = 1353; // Missile DRF exponent
    pub const AOE_DAMAGE_REDUCTION_SENSITIVITY: u32 = 1354; // Legacy sensitivity (5.5)
    pub const FALLOFF_MULTIPLIER: u32 = 517;
    pub const FALLOFF_EFFECTIVENESS: u32 = 2044; // EWAR/Neut/Remote Rep falloff in m
    pub const CHARGE_SIZE: u32 = 128;
    pub const CHARGE_GROUP_1: u32 = 604;
    pub const CHARGE_GROUP_2: u32 = 605;
    pub const CHARGE_GROUP_3: u32 = 606;
    pub const CHARGE_GROUP_4: u32 = 609;
    pub const CHARGE_GROUP_5: u32 = 610;
    pub const RELOAD_TIME: u32 = 1795;

    // Triglavian spool-up
    pub const DAMAGE_MULTIPLIER_BONUS_PER_CYCLE: u32 = 2733;
    pub const DAMAGE_MULTIPLIER_BONUS_MAX: u32 = 2734;

    // Targeting & Sensors
    pub const MAX_TARGET_RANGE: u32 = 76;
    pub const MAX_LOCKED_TARGETS: u32 = 192;
    pub const SCAN_RADAR_STRENGTH: u32 = 208;
    pub const SCAN_LADAR_STRENGTH: u32 = 209;
    pub const SCAN_MAGNETOMETRIC_STRENGTH: u32 = 210;
    pub const SCAN_GRAVIMETRIC_STRENGTH: u32 = 211;
    pub const SCAN_RESOLUTION: u32 = 564;

    // Drones & Fighters
    pub const DRONE_CAPACITY: u32 = 283;
    pub const MAX_ACTIVE_DRONES: u32 = 352;
    pub const DRONE_CONTROL_DISTANCE: u32 = 458;
    pub const ENTITY_CRUISE_SPEED: u32 = 508;
    pub const DRONE_BANDWIDTH: u32 = 1271;
    pub const DRONE_BANDWIDTH_USED: u32 = 1272;
    pub const FIGHTER_CAPACITY: u32 = 2055;
    pub const FIGHTER_TUBES: u32 = 2216;
    pub const FIGHTER_SQUADRON_MAX_SIZE: u32 = 2215;

    // Projected & Command Bursts
    pub const ENERGY_NEUT_AMOUNT: u32 = 97;
    pub const WARFARE_BUFF_1_ID: u32 = 2468;
    pub const WARFARE_BUFF_1_VALUE: u32 = 2469;
    pub const WARFARE_BUFF_2_ID: u32 = 2470;
    pub const WARFARE_BUFF_2_VALUE: u32 = 2471;
    pub const WARFARE_BUFF_3_ID: u32 = 2472;
    pub const WARFARE_BUFF_3_VALUE: u32 = 2473;
    pub const WARFARE_BUFF_4_ID: u32 = 2536;
    pub const WARFARE_BUFF_4_VALUE: u32 = 2537;

    // Skills & Requirements
    pub const REQUIRED_SKILL_1: u32 = 182;
    pub const REQUIRED_SKILL_2: u32 = 183;
    pub const REQUIRED_SKILL_3: u32 = 184;
    pub const REQUIRED_SKILL_4: u32 = 1285;
    pub const REQUIRED_SKILL_5: u32 = 1289;
    pub const REQUIRED_SKILL_6: u32 = 1290;
    pub const SKILL_LEVEL: u32 = 280;

    // Ancillary Repair / Boosters
    pub const CHARGED_ARMOR_DAMAGE_MULTIPLIER: u32 = 1886;

    // Mining Yield, Residue & Crits
    pub const MINING_AMOUNT: u32 = 77;
    pub const MINING_WASTED_VOLUME_MULTIPLIER: u32 = 3153;
    pub const MINING_WASTE_PROBABILITY: u32 = 3154;
    pub const MINING_CRIT_CHANCE: u32 = 5967;
    pub const MINING_CRIT_BONUS_YIELD: u32 = 5969;

    // Implants & Boosters
    pub const IMPLANTNESS: u32 = 331;
    pub const BOOSTERNESS: u32 = 1087;

    // Overheat bonuses & Thermodynamics heat simulation
    pub const HEAT_CAPACITY_HI: u32 = 1178;
    pub const HEAT_DISSIPATION_RATE_HI: u32 = 1179;
    pub const HEAT_ABSORBTION_RATE_MODIFIER: u32 = 1180;
    pub const HEAT_DISSIPATION_RATE_MED: u32 = 1196;
    pub const HEAT_DISSIPATION_RATE_LOW: u32 = 1198;
    pub const HEAT_CAPACITY_MED: u32 = 1199;
    pub const HEAT_CAPACITY_LOW: u32 = 1200;
    pub const OVERLOAD_ROF_BONUS: u32 = 1205;
    pub const OVERLOAD_DAMAGE_BONUS: u32 = 1206;
    pub const HEAT_DAMAGE: u32 = 1211;
    pub const REQUIRED_THERMO_DYNAMICS_SKILL: u32 = 1212;
    pub const OVERLOAD_SPEED_FACTOR_BONUS: u32 = 1222;
    pub const OVERLOAD_HARDENING_BONUS: u32 = 1223;
    pub const HEAT_GENERATION_MULTIPLIER: u32 = 1224;
    pub const OVERLOAD_ARMOR_DAMAGE_AMOUNT: u32 = 1229;
    pub const OVERLOAD_SHIELD_BONUS: u32 = 1230;
    pub const HEAT_ATTENUATION_HI: u32 = 1259;
    pub const HEAT_ATTENUATION_MED: u32 = 1261;
    pub const HEAT_ATTENUATION_LOW: u32 = 1262;
    pub const THERMODYNAMICS_SKILL_ID: u32 = 28164;
}

/// Well-known EVE Dogma Effect IDs & Categories.
pub mod effects {
    pub const LO_POWER: u32 = 11;
    pub const HI_POWER: u32 = 12;
    pub const MED_POWER: u32 = 13;
    pub const ONLINE: u32 = 16;
    pub const LAUNCHER_FITTED: u32 = 40;
    pub const TURRET_FITTED: u32 = 42;
    pub const SKILL_EFFECT: u32 = 132;
    pub const RIG_SLOT: u32 = 2663;
    pub const SUBSYSTEM: u32 = 3772;
    pub const HARDPOINT_MODIFIER_EFFECT: u32 = 3773;
    pub const SLOT_MODIFIER: u32 = 3774;
    pub const ADAPTIVE_ARMOR_HARDENER: u32 = 4928;
    pub const FUELED_SHIELD_BOOSTING: u32 = 4936;
    pub const FUELED_ARMOR_REPAIR: u32 = 5275;

    // Effect categories in CCP SDE
    pub const CAT_PASSIVE: u32 = 0;
    pub const CAT_ACTIVE: u32 = 1;
    pub const CAT_TARGET: u32 = 2;
    pub const CAT_AREA: u32 = 3;
    pub const CAT_ONLINE: u32 = 4;
    pub const CAT_OVERLOAD: u32 = 5;
    pub const CAT_SYSTEM: u32 = 7;
}
