//! Automated Pyfa-oracle regression suite validating `eve-dogma-core` calculations
//! against JSON snapshots in `/fixtures/pyfa-oracle/` within `<= 0.01%` relative tolerance.

use eve_dogma_core::{
    DamageProfile, DogmaEngine, FitState, FitWarning, FittedModule, ModuleState, SdeBundle,
    SlotType, StatsDelta,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;

const RELATIVE_TOLERANCE: f64 = 0.0001; // 0.01%

#[derive(Debug, Serialize, Deserialize)]
struct OracleFixture {
    id: String,
    description: String,
    sde_build: u32,
    fit: FitState,
    expected: ExpectedStats,
}

#[derive(Debug, Serialize, Deserialize)]
struct ExpectedStats {
    cpu_used: f64,
    cpu_output: f64,
    power_used: f64,
    power_output: f64,
    total_dps: f64,
    total_volley: f64,
    total_ehp: f64,
    shield_ehp: f64,
    armor_ehp: f64,
    hull_ehp: f64,
    max_velocity_ms: f64,
    align_time_s: f64,
    cap_stable: bool,
    #[serde(default)]
    missing_type_warnings: usize,
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("pyfa-oracle")
}

fn load_sde(build: u32) -> SdeBundle {
    let path = fixtures_dir()
        .join("sde")
        .join(format!("sde-{build}.bin.zst"));
    let bytes = fs::read(&path)
        .unwrap_or_else(|e| panic!("failed to read SDE bundle {}: {e}", path.display()));
    SdeBundle::from_zstd_bytes(&bytes)
        .unwrap_or_else(|e| panic!("failed to decode SDE bundle {}: {e}", path.display()))
}

fn assert_within_tol(fixture: &str, metric: &str, actual: f64, expected: f64) {
    let denom = expected.abs().max(1.0);
    let rel_err = (actual - expected).abs() / denom;
    assert!(
        rel_err <= RELATIVE_TOLERANCE,
        "[{fixture}] metric `{metric}` out of tolerance: actual={actual:.6}, expected={expected:.6}, rel_err={:.6}% (> 0.01%)",
        rel_err * 100.0
    );
}

#[test]
fn validate_all_pyfa_oracle_fixtures() {
    let dir = fixtures_dir();
    let mut engines: HashMap<u32, DogmaEngine> = HashMap::new();

    let mut fixture_files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("fixtures/pyfa-oracle directory must exist")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    fixture_files.sort();

    assert!(
        fixture_files.len() >= 10,
        "expected at least 10 Pyfa oracle fixtures, found {}",
        fixture_files.len()
    );

    for path in fixture_files {
        let raw = fs::read_to_string(&path).unwrap();
        let fixture: OracleFixture = serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("invalid fixture {}: {e}", path.display()));

        let engine = engines
            .entry(fixture.sde_build)
            .or_insert_with(|| DogmaEngine::new(load_sde(fixture.sde_build)));

        let stats = engine.calculate(&fixture.fit);

        assert_within_tol(&fixture.id, "cpu_used", stats.fitting.cpu_used, fixture.expected.cpu_used);
        assert_within_tol(&fixture.id, "cpu_output", stats.fitting.cpu_output, fixture.expected.cpu_output);
        assert_within_tol(&fixture.id, "power_used", stats.fitting.power_used, fixture.expected.power_used);
        assert_within_tol(&fixture.id, "power_output", stats.fitting.power_output, fixture.expected.power_output);
        assert_within_tol(&fixture.id, "total_dps", stats.offense.total_dps, fixture.expected.total_dps);
        assert_within_tol(&fixture.id, "total_volley", stats.offense.total_volley, fixture.expected.total_volley);
        assert_within_tol(&fixture.id, "total_ehp", stats.defense.total_ehp, fixture.expected.total_ehp);
        assert_within_tol(&fixture.id, "shield_ehp", stats.defense.shield.ehp, fixture.expected.shield_ehp);
        assert_within_tol(&fixture.id, "armor_ehp", stats.defense.armor.ehp, fixture.expected.armor_ehp);
        assert_within_tol(&fixture.id, "hull_ehp", stats.defense.hull.ehp, fixture.expected.hull_ehp);
        assert_within_tol(&fixture.id, "max_velocity_ms", stats.navigation.max_velocity_ms, fixture.expected.max_velocity_ms);
        assert_within_tol(&fixture.id, "align_time_s", stats.navigation.align_time_s, fixture.expected.align_time_s);
        assert_eq!(
            stats.capacitor.stable, fixture.expected.cap_stable,
            "[{}] capacitor.stable mismatch",
            fixture.id
        );

        let missing_count = stats
            .warnings
            .iter()
            .filter(|w| matches!(w, FitWarning::MissingType { .. }))
            .count();
        assert_eq!(
            missing_count, fixture.expected.missing_type_warnings,
            "[{}] missing_type_warnings mismatch",
            fixture.id
        );
    }
}

#[test]
fn verify_stacking_penalty_monotonicity_and_exact_curve() {
    let engine = DogmaEngine::new(load_sde(2710450));
    let mut fit = FitState::new(587, "Stacking Test");
    fit.modules.push(FittedModule {
        type_id: 2881, // 200mm AC II
        slot: SlotType::High,
        state: ModuleState::Active,
        charge_type_id: Some(21898),
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    let base_dps = engine.calculate(&fit).offense.total_dps;

    // Add 1st Gyrostabilizer II (+10.5% dmg, -10.5% RoF)
    fit.modules.push(FittedModule {
        type_id: 519,
        slot: SlotType::Low,
        state: ModuleState::Online,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    let one_gyro = engine.calculate(&fit).offense.total_dps;
    let ratio1 = one_gyro / base_dps;
    let expected_ratio1 = 1.105 / (1.0 - 0.105);
    assert_within_tol("stacking", "1_gyro_ratio", ratio1, expected_ratio1);

    // Add 2nd Gyrostabilizer II (stacking effectiveness S(1) = exp(-(1/2.67)^2) ≈ 0.86912)
    fit.modules.push(FittedModule {
        type_id: 519,
        slot: SlotType::Low,
        state: ModuleState::Online,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    let two_gyro = engine.calculate(&fit).offense.total_dps;
    let s1 = (-(1.0_f64 / 2.67).powi(2)).exp();
    let expected_ratio2 = expected_ratio1 * (1.0 + 0.105 * s1) / (1.0 - 0.105 * s1);
    assert_within_tol("stacking", "2_gyro_ratio", two_gyro / base_dps, expected_ratio2);
}

#[test]
fn verify_reactive_armor_hardener_converges_to_damage_profile() {
    let engine = DogmaEngine::new(load_sde(2710450));
    let mut fit = FitState::new(626, "Vexor RAH");
    fit.modules.push(FittedModule {
        type_id: 4405, // Reactive Armor Hardener
        slot: SlotType::Low,
        state: ModuleState::Active,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: Some([0.0, 0.30, 0.30, 0.0]),
        rah_auto_adapt: false,
    });

    // Manual RAH profile MUST remain independent of Defense damage_profile changes
    fit.damage_profile = DamageProfile {
        em: 1.0,
        thermal: 0.0,
        kinetic: 0.0,
        explosive: 0.0,
    };
    let manual_em = engine.calculate(&fit);
    fit.damage_profile = DamageProfile {
        em: 0.0,
        thermal: 0.0,
        kinetic: 0.0,
        explosive: 1.0,
    };
    let manual_exp = engine.calculate(&fit);
    assert!(
        (manual_em.defense.armor.resists.thermal - manual_exp.defense.armor.resists.thermal).abs()
            < 1e-9,
        "Manual RAH armor resists must not change when Defense damage_profile changes"
    );
    assert!(
        (manual_em.defense.armor.resists.explosive - manual_exp.defense.armor.resists.explosive)
            .abs()
            < 1e-9,
        "Manual RAH armor resists must not change when Defense damage_profile changes"
    );

    // Explicit opt-in auto-adapt still converges to the damage profile
    fit.modules[0].rah_auto_adapt = true;
    fit.damage_profile = DamageProfile {
        em: 0.0,
        thermal: 0.0,
        kinetic: 0.0,
        explosive: 1.0,
    };
    let stats_exp = engine.calculate(&fit);

    fit.damage_profile = DamageProfile {
        em: 1.0,
        thermal: 0.0,
        kinetic: 0.0,
        explosive: 0.0,
    };
    let stats_em = engine.calculate(&fit);

    // Under pure Explosive incoming damage, RAH shifts heavily into Explosive resistance
    assert!(
        stats_exp.defense.armor.resists.explosive > stats_em.defense.armor.resists.explosive + 0.25,
        "RAH should shift heavily into Explosive when taking pure Explosive damage"
    );
    assert!(
        stats_em.defense.armor.resists.em > stats_exp.defense.armor.resists.em + 0.20,
        "RAH should shift heavily into EM when taking pure EM damage"
    );
}

#[test]
fn verify_triglavian_spool_up_and_cross_version_delta() {
    let equinox = DogmaEngine::new(load_sde(2548210));
    let revenant = DogmaEngine::new(load_sde(2710450));

    let mut vedmak = FitState::new(47270, "Vedmak Spool");
    vedmak.modules.push(FittedModule {
        type_id: 47281,
        slot: SlotType::High,
        state: ModuleState::Active,
        charge_type_id: Some(47911),
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: Some(0.0),
        rah_resists: None,
        rah_auto_adapt: false,
    });
    let cold_dps = revenant.calculate(&vedmak).offense.total_dps;

    vedmak.modules[0].spool_factor = Some(1.0);
    let spooled_dps = revenant.calculate(&vedmak).offense.total_dps;
    assert_within_tol("spool", "max_spool_ratio", spooled_dps / cold_dps, 2.5);

    // Cross-version delta: Revenant buffed Vedmak armor HP from 1750 -> 1850
    let eq_stats = equinox.calculate(&vedmak);
    let rev_stats = revenant.calculate(&vedmak);
    let delta = StatsDelta::compute(&eq_stats, &rev_stats);
    assert!(
        delta.armor_ehp_delta > 150.0,
        "Revenant should buff Vedmak armor EHP (got {:.2})",
        delta.armor_ehp_delta
    );
}

#[test]
fn verify_mwd_and_afterburner_cannot_both_be_active() {
    let engine = DogmaEngine::new(load_sde(2710450));

    let mut fit_mwd_only = FitState::new(587, "Rifter MWD");
    fit_mwd_only.modules.push(FittedModule {
        type_id: 5973, // 5MN Y-T8 Compact Microwarpdrive
        slot: SlotType::Mid,
        state: ModuleState::Active,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    fit_mwd_only.modules.push(FittedModule {
        type_id: 5975, // 1MN Afterburner II (Online only)
        slot: SlotType::Mid,
        state: ModuleState::Online,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    let mwd_only_stats = engine.calculate(&fit_mwd_only);

    // Force both MWD and AB to Active — engine must clamp the second prop mod to Online
    let mut fit_both = fit_mwd_only.clone();
    fit_both.modules[1].state = ModuleState::Active;
    let both_stats = engine.calculate(&fit_both);

    assert!(
        (both_stats.navigation.max_velocity_ms - mwd_only_stats.navigation.max_velocity_ms).abs()
            < 1e-6,
        "MWD + AB must not stack velocity: both={:.2} vs mwd_only={:.2}",
        both_stats.navigation.max_velocity_ms,
        mwd_only_stats.navigation.max_velocity_ms
    );
    assert!(
        (both_stats.capacitor.total_drain_gjs - mwd_only_stats.capacitor.total_drain_gjs).abs()
            < 1e-6,
        "Clamped second prop mod must not drain capacitor"
    );
}

#[test]
fn verify_cloak_suppresses_all_other_active_modules() {
    let mut sde = load_sde(2710450);
    // Insert a Cloaking Device (group 330) into the sample SDE
    sde.numeric.types.insert(
        11577,
        eve_dogma_core::TypeRecord {
            type_id: 11577,
            group_id: eve_dogma_core::constants::groups::CLOAKING_DEVICE,
            category_id: eve_dogma_core::constants::categories::MODULE,
            market_group_id: None,
            mass: 0.0,
            volume: 5.0,
            capacity: 0.0,
            radius: 0.0,
            meta_group_id: Some(2),
            variation_parent_type_id: None,
            published: true,
        },
    );
    sde.strings
        .type_names
        .insert(11577, "Improved Cloaking Device II".to_string());
    sde.numeric.type_dogma.insert(
        11577,
        eve_dogma_core::TypeDogma {
            attributes: vec![
                (eve_dogma_core::constants::attrs::CPU, 60.0),
                (eve_dogma_core::constants::attrs::POWER, 1.0),
            ],
            effects: vec![
                (eve_dogma_core::constants::effects::HI_POWER, false),
                (eve_dogma_core::constants::effects::ONLINE, false),
            ],
        },
    );

    let engine = DogmaEngine::new(sde);
    let mut fit = FitState::new(587, "Rifter Cloak");
    fit.modules.push(FittedModule {
        type_id: 11577, // Cloaking Device
        slot: SlotType::High,
        state: ModuleState::Online,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    fit.modules.push(FittedModule {
        type_id: 2881, // 200mm AutoCannon II
        slot: SlotType::High,
        state: ModuleState::Active,
        charge_type_id: Some(21898), // Republic Fleet Phased Plasma S
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    fit.modules.push(FittedModule {
        type_id: 5973, // 5MN MWD
        slot: SlotType::Mid,
        state: ModuleState::Active,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });

    let uncloaked = engine.calculate(&fit);
    assert!(uncloaked.offense.total_dps > 10.0);
    assert!(uncloaked.navigation.max_velocity_ms > 1500.0);

    // Activate cloak while leaving turret & MWD marked Active: engine must suppress both to Online
    fit.modules[0].state = ModuleState::Active;
    let cloaked = engine.calculate(&fit);
    assert!(
        cloaked.offense.total_dps.abs() < 1e-6,
        "Active cloak must suppress turret DPS (got {:.2})",
        cloaked.offense.total_dps
    );
    assert!(
        cloaked.navigation.max_velocity_ms < 600.0,
        "Active cloak must suppress MWD speed boost (got {:.2})",
        cloaked.navigation.max_velocity_ms
    );
    assert!(
        cloaked.capacitor.total_drain_gjs.abs() < 1e-6,
        "Active cloak must suppress active module cap drain"
    );
}

#[test]
fn verify_misc_column_units_webs_points_scrams_and_hic_scripts() {
    use eve_dogma_core::{constants::{attrs, categories, effects, groups}, TypeDogma, TypeRecord};

    let mut sde = load_sde(2710450);
    let add_mod = |sde: &mut SdeBundle, tid: u32, name: &str, gid: u32, mod_attrs: Vec<(u32, f64)>| {
        sde.numeric.types.insert(
            tid,
            TypeRecord {
                type_id: tid,
                group_id: gid,
                category_id: categories::MODULE,
                market_group_id: None,
                mass: 0.0,
                volume: 5.0,
                capacity: 0.0,
                radius: 0.0,
                meta_group_id: Some(2),
                variation_parent_type_id: None,
                published: true,
            },
        );
        sde.strings.type_names.insert(tid, name.to_string());
        sde.numeric.type_dogma.insert(
            tid,
            TypeDogma {
                attributes: mod_attrs,
                effects: vec![(effects::MED_POWER, false), (effects::ONLINE, false)],
            },
        );
    };
    let add_charge = |sde: &mut SdeBundle, tid: u32, name: &str| {
        sde.numeric.types.insert(
            tid,
            TypeRecord {
                type_id: tid,
                group_id: 908,
                category_id: categories::CHARGE,
                market_group_id: None,
                mass: 0.0,
                volume: 1.0,
                capacity: 0.0,
                radius: 0.0,
                meta_group_id: Some(1),
                variation_parent_type_id: None,
                published: true,
            },
        );
        sde.strings.type_names.insert(tid, name.to_string());
    };

    add_mod(&mut sde, 527, "Stasis Webifier II", groups::STASIS_WEB, vec![(attrs::SPEED_FACTOR, -60.0)]);
    add_mod(
        &mut sde,
        3244,
        "Warp Disruptor II",
        groups::WARP_SCRAMBLER,
        vec![(attrs::WARP_SCRAMBLE_STRENGTH, 1.0)],
    );
    add_mod(
        &mut sde,
        448,
        "Warp Scrambler II",
        groups::WARP_SCRAMBLER,
        vec![
            (attrs::WARP_SCRAMBLE_STRENGTH, 2.0),
            (attrs::ACTIVATION_BLOCKED_STRENGTH, 1.0),
            (attrs::DISALLOW_MJD, 1.0),
        ],
    );
    add_mod(
        &mut sde,
        4248,
        "Warp Disruption Field Generator II",
        groups::WARP_DISRUPT_FIELD_GENERATOR,
        vec![
            (attrs::WARP_SCRAMBLE_RANGE, 20000.0),
            (attrs::WARP_SCRAMBLE_STRENGTH, 100.0),
        ],
    );
    add_charge(&mut sde, 29003, "Focused Warp Disruption Script");
    add_charge(&mut sde, 45010, "Focused Warp Scrambling Script");

    // Add a Heavy Missile Launcher II + Scourge Fury Heavy Missile for launcher Misc checks
    sde.numeric.types.insert(
        2410,
        TypeRecord {
            type_id: 2410,
            group_id: groups::MISSILE_LAUNCHER_HEAVY,
            category_id: categories::MODULE,
            market_group_id: None,
            mass: 0.0,
            volume: 10.0,
            capacity: 0.0,
            radius: 0.0,
            meta_group_id: Some(2),
            variation_parent_type_id: None,
            published: true,
        },
    );
    sde.strings
        .type_names
        .insert(2410, "Heavy Missile Launcher II".to_string());
    sde.numeric.type_dogma.insert(
        2410,
        TypeDogma {
            attributes: vec![(attrs::SPEED, 7500.0)],
            effects: vec![
                (effects::HI_POWER, false),
                (effects::ONLINE, false),
                (effects::LAUNCHER_FITTED, false),
            ],
        },
    );
    sde.numeric.types.insert(
        2629,
        TypeRecord {
            type_id: 2629,
            group_id: 655,
            category_id: categories::CHARGE,
            market_group_id: None,
            mass: 0.0,
            volume: 0.03,
            capacity: 0.0,
            radius: 0.0,
            meta_group_id: Some(2),
            variation_parent_type_id: None,
            published: true,
        },
    );
    sde.strings
        .type_names
        .insert(2629, "Scourge Fury Heavy Missile".to_string());
    sde.numeric.type_dogma.insert(
        2629,
        TypeDogma {
            attributes: vec![
                (attrs::AOE_CLOUD_SIZE, 241.0),
                (attrs::MAX_VELOCITY, 4300.0),
                (attrs::AOE_VELOCITY, 71.0),
                (attrs::EXPLOSION_DELAY, 4875.0),
            ],
            effects: Vec::new(),
        },
    );

    let engine = DogmaEngine::new(sde);
    let mk = |tid: u32, slot: SlotType, cid: Option<u32>| FittedModule {
        type_id: tid,
        slot,
        state: ModuleState::Active,
        charge_type_id: cid,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    let mut fit = FitState::new(587, "Misc Units Test");
    fit.modules = vec![
        mk(527, SlotType::Mid, None),          // 0: Web II
        mk(3244, SlotType::Mid, None),         // 1: Warp Disruptor II
        mk(448, SlotType::Mid, None),          // 2: Warp Scrambler II
        mk(4248, SlotType::Mid, None),         // 3: HIC WDFG (no script)
        mk(4248, SlotType::Mid, Some(29003)),  // 4: HIC WDFG + Focused Point
        mk(4248, SlotType::Mid, Some(45010)),  // 5: HIC WDFG + Focused Scram
        mk(519, SlotType::Low, None),          // 6: Gyrostabilizer II
        mk(2410, SlotType::High, Some(2629)),  // 7: HML II + Scourge Fury Heavy Missile
        mk(2410, SlotType::High, None),        // 8: HML II (unloaded)
    ];

    let stats = engine.calculate(&fit);
    assert_eq!(stats.module_stats[0].misc_info, "-60% vel");
    assert_eq!(stats.module_stats[1].misc_info, "◎ 1 pt");
    assert_eq!(stats.module_stats[2].misc_info, "⊗ 2 scram");
    assert_eq!(stats.module_stats[3].misc_info, "Bubble");
    assert!(!stats.module_stats[3].misc_info.contains('∞'));
    assert_eq!(stats.module_stats[4].misc_info, "◎ ∞ pt");
    assert_eq!(stats.module_stats[5].misc_info, "⊗ ∞ scram");
    assert_ne!(stats.module_stats[4].misc_info, stats.module_stats[5].misc_info);
    assert!(stats.module_stats[6].misc_info.ends_with("% DPS"));
    assert_eq!(stats.module_stats[7].misc_info, "241m · 4.3k m/s");
    assert_eq!(stats.module_stats[8].misc_info, "");
}

#[test]
fn verify_prop_modules_affect_mass_align_and_sig_radius_with_plates() {
    use eve_dogma_core::{
        constants::{attrs, categories, effects, groups},
        DogmaEffectRecord, TypeDogma, TypeRecord,
    };

    let mut sde = load_sde(2710450);
    // Simulate real CCP SDE `moduleBonusMicrowarpdrive` (6730) & `moduleBonusAfterburner` (6731)
    // which have empty `modifiers` (CCP hardcodes mass/sig/speed in the game engine).
    for eid in [6730_u32, 6731] {
        sde.numeric.dogma_effects.insert(
            eid,
            DogmaEffectRecord {
                effect_id: eid,
                effect_category: effects::CAT_ACTIVE,
                is_assistance: false,
                is_offensive: false,
                discharge_attribute_id: None,
                duration_attribute_id: None,
                range_attribute_id: None,
                falloff_attribute_id: None,
                tracking_speed_attribute_id: None,
                modifiers: Vec::new(),
            },
        );
    }

    // Replace synthetic prop mod effect on 50MN MWD (5945) & 1MN AB II (5975) with empty CCP effects
    sde.numeric.types.insert(
        35659,
        TypeRecord {
            type_id: 35659,
            group_id: groups::PROPULSION_MODULE,
            category_id: categories::MODULE,
            market_group_id: None,
            mass: 0.0,
            volume: 10.0,
            capacity: 0.0,
            radius: 0.0,
            meta_group_id: Some(1),
            variation_parent_type_id: None,
            published: true,
        },
    );
    sde.strings
        .type_names
        .insert(35659, "50MN Y-T8 Compact Microwarpdrive".to_string());
    sde.numeric.type_dogma.insert(
        35659,
        TypeDogma {
            attributes: vec![
                (attrs::SPEED_FACTOR, 505.0),
                (567, 15_000_000.0), // speedBoostFactor
                (attrs::MASS_ADDITION, 5_000_000.0),
                (attrs::SIGNATURE_RADIUS_BONUS, 500.0),
                (attrs::DURATION, 10_000.0),
            ],
            effects: vec![
                (effects::MED_POWER, false),
                (effects::ONLINE, false),
                (6730, true),
            ],
        },
    );

    sde.numeric.types.insert(
        12058,
        TypeRecord {
            type_id: 12058,
            group_id: groups::PROPULSION_MODULE,
            category_id: categories::MODULE,
            market_group_id: None,
            mass: 0.0,
            volume: 10.0,
            capacity: 0.0,
            radius: 0.0,
            meta_group_id: Some(2),
            variation_parent_type_id: None,
            published: true,
        },
    );
    sde.strings
        .type_names
        .insert(12058, "10MN Afterburner II".to_string());
    sde.numeric.type_dogma.insert(
        12058,
        TypeDogma {
            attributes: vec![
                (attrs::SPEED_FACTOR, 135.0),
                (567, 15_000_000.0), // speedBoostFactor
                (attrs::MASS_ADDITION, 5_000_000.0),
                (attrs::DURATION, 10_000.0),
            ],
            effects: vec![
                (effects::MED_POWER, false),
                (effects::ONLINE, false),
                (6731, true),
            ],
        },
    );

    let engine = DogmaEngine::new(sde);
    let mut fit = FitState::new(626, "Plated Vexor Prop Test");
    // Fit 1600mm Steel Plates II (already modifies ship mass above base hull mass!)
    fit.modules.push(FittedModule {
        type_id: 20353,
        slot: SlotType::Low,
        state: ModuleState::Online,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    fit.modules.push(FittedModule {
        type_id: 35659, // 50MN MWD
        slot: SlotType::Mid,
        state: ModuleState::Online,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    fit.modules.push(FittedModule {
        type_id: 12058, // 10MN AB II
        slot: SlotType::Mid,
        state: ModuleState::Online,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });

    let off = engine.calculate(&fit);

    // Activate MWD: mass += 5M kg, align scales with mass, sig radius *= 6.0 (+500%)
    fit.modules[1].state = ModuleState::Active;
    let mwd = engine.calculate(&fit);
    assert!(
        (mwd.navigation.mass_kg - (off.navigation.mass_kg + 5_000_000.0)).abs() < 1.0,
        "Active MWD must add 5M kg mass even on plated ship: off={}, mwd={}",
        off.navigation.mass_kg,
        mwd.navigation.mass_kg
    );
    assert!(
        (mwd.navigation.signature_radius_m - off.navigation.signature_radius_m * 6.0).abs() < 0.1,
        "Active MWD must bloom signature radius by +500%: off={}, mwd={}",
        off.navigation.signature_radius_m,
        mwd.navigation.signature_radius_m
    );
    let expected_align_ratio = mwd.navigation.mass_kg / off.navigation.mass_kg;
    assert!(
        ((mwd.navigation.align_time_s / off.navigation.align_time_s) - expected_align_ratio).abs()
            < 1e-4,
        "Active MWD must increase align time proportionally to added mass"
    );

    // Switch to AB: mass += 5M kg, align increases, sig radius stays at base (no bloom)
    fit.modules[1].state = ModuleState::Online;
    fit.modules[2].state = ModuleState::Active;
    let ab = engine.calculate(&fit);
    assert!(
        (ab.navigation.mass_kg - (off.navigation.mass_kg + 5_000_000.0)).abs() < 1.0,
        "Active AB must add 5M kg mass even on plated ship"
    );
    assert!(
        (ab.navigation.signature_radius_m - off.navigation.signature_radius_m).abs() < 1e-6,
        "Active AB must NOT bloom signature radius"
    );
    assert!(
        ab.navigation.align_time_s > off.navigation.align_time_s * 1.2,
        "Active AB must increase align time"
    );
}

#[test]
fn verify_naga_navy_issue_torpedo_dps_matches_pyfa() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let bla2_id = name_idx["medium bay loading accelerator ii"];
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, state: ModuleState, cid: Option<u32>| FittedModule {
        type_id: tid,
        slot,
        state,
        charge_type_id: cid,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // [Naga Navy Issue, Bash Alt]
    let mut fit = FitState::new(95630, "Bash Alt");
    fit.modules = vec![
        // Lows: 3x Ballistic Control System II
        mk(22291, SlotType::Low, ModuleState::Online, None),
        mk(22291, SlotType::Low, ModuleState::Online, None),
        mk(22291, SlotType::Low, ModuleState::Online, None),
        // Highs: 6x Torpedo Launcher II (Scourge Rage Torpedo) + Prototype Cloaking Device I
        mk(2420, SlotType::High, ModuleState::Active, Some(24521)),
        mk(2420, SlotType::High, ModuleState::Active, Some(24521)),
        mk(2420, SlotType::High, ModuleState::Active, Some(24521)),
        mk(2420, SlotType::High, ModuleState::Active, Some(24521)),
        mk(2420, SlotType::High, ModuleState::Active, Some(24521)),
        mk(2420, SlotType::High, ModuleState::Active, Some(24521)),
        mk(11370, SlotType::High, ModuleState::Online, None),
        // Rig: Medium Bay Loading Accelerator II
        mk(bla2_id, SlotType::Rig, ModuleState::Online, None),
    ];
    fit.boosters = vec![eve_dogma_core::FittedAugmentation {
        type_id: 45998, // Agency 'Pyrolancea' DB3 Dose I
        active: true,
    }];

    let stats = engine.calculate(&fit);
    println!(
        "Naga Navy Issue Bash Alt DPS = {:.2}, Volley = {:.2}, Cycle = {:.4}s",
        stats.offense.total_dps,
        stats.offense.total_volley,
        stats.module_stats[3].cycle_time_s
    );
    assert!(
        (stats.offense.total_dps - 1612.48).abs() < 2.0,
        "Naga Navy Issue DPS should match Pyfa (~1612 DPS), got {:.2}",
        stats.offense.total_dps
    );
}

#[test]
fn verify_naglfar_siege_and_gyrostabilizer_per_op_stacking() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, state: ModuleState, cid: Option<u32>| FittedModule {
        type_id: tid,
        slot,
        state,
        charge_type_id: cid,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // [Naglfar, [REKTD] Delve Gank]
    // Siege Module II uses PostPercent (+840% turret dmg), while Gyrostabilizer II uses PostMul (x1.10).
    // Per CCP's Dogma engine, PostPercent and PostMul have independent stacking penalty buckets.
    let mut nag = FitState::new(name_idx["naglfar"], "[REKTD] Delve Gank");
    nag.modules = vec![
        mk(name_idx["damage control ii"], SlotType::Low, ModuleState::Online, None),
        mk(name_idx["gyrostabilizer ii"], SlotType::Low, ModuleState::Online, None),
        mk(name_idx["gyrostabilizer ii"], SlotType::Low, ModuleState::Online, None),
        mk(name_idx["gyrostabilizer ii"], SlotType::Low, ModuleState::Online, None),
        mk(name_idx["tracking enhancer ii"], SlotType::Low, ModuleState::Online, None),
        mk(
            name_idx["hexa 2500mm repeating cannon ii"],
            SlotType::High,
            ModuleState::Active,
            Some(name_idx["hail xl"]),
        ),
        mk(name_idx["siege module ii"], SlotType::High, ModuleState::Active, None),
        mk(
            name_idx["hexa 2500mm repeating cannon ii"],
            SlotType::High,
            ModuleState::Active,
            Some(name_idx["hail xl"]),
        ),
        mk(
            name_idx["hexa 2500mm repeating cannon ii"],
            SlotType::High,
            ModuleState::Active,
            Some(name_idx["hail xl"]),
        ),
    ];
    nag.implants = vec![
        eve_dogma_core::FittedAugmentation {
            type_id: name_idx["zainou 'gnome' shield management sm-703"],
            active: true,
        },
        eve_dogma_core::FittedAugmentation {
            type_id: name_idx["eifyr and co. 'gunslinger' surgical strike ss-903"],
            active: true,
        },
    ];
    nag.boosters = vec![eve_dogma_core::FittedAugmentation {
        type_id: name_idx["agency 'pyrolancea' db7 dose iii"],
        active: true,
    }];

    let stats = engine.calculate(&nag);
    assert!(
        (stats.offense.total_volley - 49_917.54).abs() < 2.0,
        "Naglfar volley should match Pyfa (~49,918), got {:.2}",
        stats.offense.total_volley
    );
    assert!(
        (stats.offense.total_dps - 15_112.51).abs() < 2.0,
        "Naglfar DPS should match exact Pyfa All-V (~15,113), got {:.2}",
        stats.offense.total_dps
    );
}

#[test]
fn verify_all_weapon_damage_mods_and_skills_live_sde() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, state: ModuleState, cid: Option<u32>| FittedModule {
        type_id: tid,
        slot,
        state,
        charge_type_id: cid,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // Turrets: Gyro II (Projectile), MagStab II (Hybrid), Heat Sink II (Energy), Vorton Tuning II
    // Each T2 mod gives x1.10 dmg and x0.895 ROF => 3x stacked ratio = 1.65293
    let turret_cases = [
        ("hurricane", "425mm autocannon ii", "hail m", "gyrostabilizer ii", 1.6529),
        ("megathron", "neutron blaster cannon ii", "void l", "magnetic field stabilizer ii", 1.6529),
        ("apocalypse", "mega pulse laser ii", "conflagration l", "heat sink ii", 1.6529),
        ("vedmak", "heavy entropic disintegrator ii", "occult m", "entropic radiation sink ii", 1.5700),
    ];
    for (ship, gun, ammo, dmg_mod, expected_3x_ratio) in turret_cases {
        let mut fit = FitState::new(name_idx[ship], ship);
        fit.modules = vec![mk(name_idx[gun], SlotType::High, ModuleState::Active, Some(name_idx[ammo]))];
        let base = engine.calculate(&fit);
        assert!(base.offense.total_dps > 10.0, "{} base DPS missing", ship);
        for _ in 0..3 {
            fit.modules.push(mk(name_idx[dmg_mod], SlotType::Low, ModuleState::Online, None));
        }
        let boosted = engine.calculate(&fit);
        let ratio = boosted.offense.total_dps / base.offense.total_dps;
        assert!(
            (ratio - expected_3x_ratio).abs() < 0.005,
            "{} + 3x {} DPS ratio expected ~{:.4}, got {:.4}",
            ship, dmg_mod, expected_3x_ratio, ratio
        );
    }

    // Drones: Vexor + 5x Hammerhead II + 3x Drone Damage Amplifier II (+20.5% stacked 3x => x1.5858)
    let mut vex = FitState::new(626, "Vexor DDA");
    vex.drones = vec![eve_dogma_core::FittedDrone {
        type_id: 2185, // Hammerhead II
        quantity: 5,
        active_count: 5,
    }];
    let d0 = engine.calculate(&vex);
    for _ in 0..3 {
        vex.modules.push(mk(
            name_idx["drone damage amplifier ii"],
            SlotType::Low,
            ModuleState::Online,
            None,
        ));
    }
    let d3 = engine.calculate(&vex);
    assert!(
        (d3.offense.drone_dps / d0.offense.drone_dps - 1.5858).abs() < 0.005,
        "3x DDA II ratio expected ~1.5858, got {:.4}",
        d3.offense.drone_dps / d0.offense.drone_dps
    );
}

#[test]
fn verify_shield_amplifiers_hardeners_and_damage_control_stacking() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, state: ModuleState| FittedModule {
        type_id: tid,
        slot,
        state,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // Naga Navy Issue base shield resists: EM 0%, TH 20%, KI 40%, EX 50%
    // With EM Shield Amp II (-37.5% * 1.25 from EM Shield Comp V = -46.875%)
    // + Therm Shield Amp II (-46.875%) + 2x Multispectrum Shield Hardener II (-32.5% each):
    // All four are PostPercent and stacking-penalize together!
    let mut nni = FitState::new(95630, "Shield Tank");
    nni.modules = vec![
        mk(name_idx["multispectrum shield hardener ii"], SlotType::Mid, ModuleState::Active),
        mk(name_idx["multispectrum shield hardener ii"], SlotType::Mid, ModuleState::Active),
        mk(name_idx["em shield amplifier ii"], SlotType::Mid, ModuleState::Online),
        mk(name_idx["thermal shield amplifier ii"], SlotType::Mid, ModuleState::Online),
    ];
    let tank = engine.calculate(&nni);
    assert!((tank.defense.shield.resists.em - 0.6895).abs() < 0.001);
    assert!((tank.defense.shield.resists.thermal - 0.7516).abs() < 0.001);
    assert!((tank.defense.shield.resists.kinetic - 0.7094).abs() < 0.001);
    assert!((tank.defense.shield.resists.explosive - 0.7578).abs() < 0.001);

    // Adding Damage Control II (PreMul 0.875 on shield, 0.40 on hull) must NOT stacking-penalize
    // against PostPercent hardeners/amplifiers: resonance *= 0.875 cleanly.
    nni.modules.push(mk(name_idx["damage control ii"], SlotType::Low, ModuleState::Online));
    let with_dc = engine.calculate(&nni);
    let expected_em = 1.0 - (1.0 - tank.defense.shield.resists.em) * 0.875;
    assert!(
        (with_dc.defense.shield.resists.em - expected_em).abs() < 1e-4,
        "DC II (PreMul) must not stacking-penalize against PostPercent shield hardeners/amps: got {:.4}, expected {:.4}",
        with_dc.defense.shield.resists.em, expected_em
    );
}

#[test]
fn verify_pirate_implant_sets_scale_properly() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let make_set = |prefix: &str| -> Vec<eve_dogma_core::FittedAugmentation> {
        ["alpha", "beta", "gamma", "delta", "epsilon", "omega"]
            .iter()
            .map(|grade| {
                let key = format!("{} {}", prefix, grade);
                eve_dogma_core::FittedAugmentation {
                    type_id: name_idx[&key],
                    active: true,
                }
            })
            .collect()
    };

    // High-grade Snake 1-6: +24.71% max velocity (1.15^5 * 3.0 multiplier on Alpha..Epsilon)
    let mut rif = FitState::new(587, "Snake Rifter");
    let r0 = engine.calculate(&rif);
    rif.implants = make_set("high-grade snake");
    let r_snake = engine.calculate(&rif);
    let vel_ratio = r_snake.navigation.max_velocity_ms / r0.navigation.max_velocity_ms;
    assert!(
        (vel_ratio - 1.2471).abs() < 0.002,
        "HG Snake 1-6 should boost velocity by ~+24.71% (x1.2471), got x{:.4}",
        vel_ratio
    );

    // High-grade Amulet 1-6: +53.64% armor HP (1.15^5 * 1.5 multiplier on 1,2,3,4,5%)
    let mut amu = FitState::new(587, "Amulet Rifter");
    let a0 = engine.calculate(&amu);
    amu.implants = make_set("high-grade amulet");
    let a_amu = engine.calculate(&amu);
    let armor_ratio = a_amu.defense.armor.hp / a0.defense.armor.hp;
    assert!(
        (armor_ratio - 1.5364).abs() < 0.002,
        "HG Amulet 1-6 should boost armor HP by ~+53.64% (x1.5364), got x{:.4}",
        armor_ratio
    );

    // High-grade Crystal 1-6: +53.64% shield boost amount on shield boosters
    let mut cry = FitState::new(626, "Crystal Vexor");
    cry.modules.push(FittedModule {
        type_id: name_idx["medium shield booster ii"],
        slot: SlotType::Mid,
        state: ModuleState::Active,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    });
    let c0 = engine.calculate(&cry);
    cry.implants = make_set("high-grade crystal");
    let c_cry = engine.calculate(&cry);
    let boost_ratio = c_cry.defense.shield_boost_hps / c0.defense.shield_boost_hps;
    assert!(
        (boost_ratio - 1.5364).abs() < 0.002,
        "HG Crystal 1-6 should boost shield booster by ~+53.64% (x1.5364), got x{:.4}",
        boost_ratio
    );
}

#[test]
fn verify_ancillary_armor_repairer_and_shield_booster_mechanics() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, cid: Option<u32>| FittedModule {
        type_id: tid,
        slot,
        state: ModuleState::Active,
        charge_type_id: cid,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // Ancillary Armor Repairer: 3x repair amount when loaded with Nanite Repair Paste
    let mut aar = FitState::new(626, "AAR");
    aar.modules = vec![mk(name_idx["medium ancillary armor repairer"], SlotType::Low, None)];
    let empty_aar = engine.calculate(&aar);
    aar.modules[0].charge_type_id = Some(name_idx["nanite repair paste"]);
    let paste_aar = engine.calculate(&aar);
    assert!(
        (paste_aar.defense.armor_repair_hps / empty_aar.defense.armor_repair_hps - 3.0).abs() < 1e-4,
        "Loaded AAR must repair 3x unloaded: empty={:.2}, paste={:.2}",
        empty_aar.defense.armor_repair_hps,
        paste_aar.defense.armor_repair_hps
    );

    // Ancillary Shield Booster: 0 GJ/s cap drain (and NOT positive cap injection!) when loaded with Cap Boosters
    let mut asb = FitState::new(626, "ASB");
    asb.modules = vec![mk(name_idx["large ancillary shield booster"], SlotType::Mid, None)];
    let empty_asb = engine.calculate(&asb);
    assert!(empty_asb.capacitor.total_drain_gjs > 10.0);
    asb.modules[0].charge_type_id = Some(name_idx["navy cap booster 150"]);
    let loaded_asb = engine.calculate(&asb);
    assert!(
        loaded_asb.capacitor.total_drain_gjs.abs() < 1e-6,
        "Loaded ASB must consume 0 ship capacitor, got {:.2} GJ/s",
        loaded_asb.capacitor.total_drain_gjs
    );
    assert!(
        loaded_asb.module_stats[0].cap_rate_gjs.abs() < 1e-6,
        "Loaded ASB must not report bogus positive cap injection, got {:.2} GJ/s",
        loaded_asb.module_stats[0].cap_rate_gjs
    );
    assert!(
        loaded_asb.module_stats[0].misc_info.ends_with("HP/s"),
        "Loaded ASB Misc column should show shield boost HP/s, got {:?}",
        loaded_asb.module_stats[0].misc_info
    );
}

#[test]
fn verify_augoror_self_projected_cap_chain() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, state: ModuleState| FittedModule {
        type_id: tid,
        slot,
        state,
        charge_type_id: None,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // [Augoror, Cap transfer aug]
    let mut aug = FitState::new(name_idx["augoror"], "Cap transfer aug");
    aug.modules = vec![
        mk(name_idx["damage control ii"], SlotType::Low, ModuleState::Online),
        mk(name_idx["multispectrum coating ii"], SlotType::Low, ModuleState::Online),
        mk(name_idx["multispectrum energized membrane ii"], SlotType::Low, ModuleState::Online),
        mk(name_idx["explosive armor hardener ii"], SlotType::Low, ModuleState::Active),
        mk(name_idx["800mm rolled tungsten compact plates"], SlotType::Low, ModuleState::Online),
        mk(name_idx["f-90 compact sensor booster"], SlotType::Mid, ModuleState::Active),
        mk(name_idx["10mn y-s8 compact afterburner"], SlotType::Mid, ModuleState::Active),
        mk(name_idx["eutectic compact cap recharger"], SlotType::Mid, ModuleState::Online),
        mk(name_idx["medium inductive compact remote capacitor transmitter"], SlotType::High, ModuleState::Active),
        mk(name_idx["medium inductive compact remote capacitor transmitter"], SlotType::High, ModuleState::Active),
        mk(name_idx["medium inductive compact remote capacitor transmitter"], SlotType::High, ModuleState::Active),
        mk(name_idx["medium inductive compact remote capacitor transmitter"], SlotType::High, ModuleState::Active),
        mk(name_idx["large remote capacitor transmitter ii"], SlotType::High, ModuleState::Active),
        mk(name_idx["medium trimark armor pump i"], SlotType::Rig, ModuleState::Online),
        mk(name_idx["medium trimark armor pump i"], SlotType::Rig, ModuleState::Online),
        mk(name_idx["medium ancillary current router i"], SlotType::Rig, ModuleState::Online),
    ];

    let solo = engine.calculate(&aug);
    // Remote Cap Transmitters on self must report negative cap drain in module_stats (not positive injection)
    assert!(
        solo.module_stats[8].cap_rate_gjs < 0.0,
        "Own Remote Cap Transmitter must drain cap on self, got {:.2} GJ/s",
        solo.module_stats[8].cap_rate_gjs
    );
    assert!(
        !solo.capacitor.stable,
        "Solo Augoror running 5 remote cap transmitters should be cap-unstable (got stable={})",
        solo.capacitor.stable
    );

    // Project the Augoror fit onto ITSELF (1x cap-chain buddy)
    let chained = engine.calculate_with_external(&aug, &[(aug.clone(), 1)], &[]);
    println!(
        "Augoror SOLO: stable={}, drain={:.2} GJ/s, delta={:.2} GJ/s, lasts={:?}s",
        solo.capacitor.stable, solo.capacitor.total_drain_gjs, solo.capacitor.peak_delta_gjs, solo.capacitor.time_to_empty_s
    );
    println!(
        "Augoror SELF-PROJECTED (1x): stable={} ({:.1}%), net_drain={:.2} GJ/s, delta={:.2} GJ/s",
        chained.capacitor.stable,
        chained.capacitor.stable_fraction * 100.0,
        chained.capacitor.total_drain_gjs,
        chained.capacitor.peak_delta_gjs
    );
    assert!(
        chained.capacitor.total_drain_gjs < solo.capacitor.total_drain_gjs - 50.0,
        "Self-projected Augoror must receive large incoming remote capacitor transfer: solo_drain={:.2}, chained_drain={:.2}",
        solo.capacitor.total_drain_gjs,
        chained.capacitor.total_drain_gjs
    );
    assert!(
        chained.capacitor.stable,
        "Self-projected Augoror cap chain should be cap-stable! (net_drain={:.2}, peak_delta={:.2})",
        chained.capacitor.total_drain_gjs,
        chained.capacitor.peak_delta_gjs
    );
}

#[test]
fn verify_cap_booster_impacts_capacitor_stats() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, state: ModuleState, cid: Option<u32>| FittedModule {
        type_id: tid,
        slot,
        state,
        charge_type_id: cid,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // Vexor with MWD + Medium Armor Repairer II (unstable without cap booster)
    let mut fit = FitState::new(626, "Cap Booster Test");
    fit.modules = vec![
        mk(name_idx["50mn y-t8 compact microwarpdrive"], SlotType::Mid, ModuleState::Active, None),
        mk(name_idx["medium armor repairer ii"], SlotType::Low, ModuleState::Active, None),
        mk(
            name_idx["medium capacitor booster ii"],
            SlotType::Mid,
            ModuleState::Online,
            Some(name_idx["navy cap booster 800"]),
        ),
    ];
    let booster_off = engine.calculate(&fit);
    assert!(
        !booster_off.capacitor.stable,
        "Vexor with MWD + MAR II and inactive Cap Booster should be cap-unstable"
    );

    // Activate Medium Capacitor Booster II (28 m3 holds 1x Navy 800 at 16 m3, 12s cycle + 10s reload => +36.36 GJ/s)
    fit.modules[2].state = ModuleState::Active;
    let booster_on = engine.calculate(&fit);
    let delta_gain = booster_on.capacitor.peak_delta_gjs - booster_off.capacitor.peak_delta_gjs;
    assert!(
        (delta_gain - (800.0 / 22.0)).abs() < 0.2,
        "Active Medium Cap Booster II (1x Navy 800, 12s cycle, 10s reload) should add ~36.36 GJ/s, got {:.2}",
        delta_gain
    );
    assert!(
        booster_on.capacitor.stable,
        "Active Medium Cap Booster II must stabilize Vexor cap (stable={}, lasts={:?})",
        booster_on.capacitor.stable,
        booster_on.capacitor.time_to_empty_s
    );

    // Multi-shot clip: Navy Cap Booster 400 (8 m3 -> 3 shots in 28 m3 => 1200 / (3*12 + 10) = 26.09 GJ/s)
    fit.modules[2].charge_type_id = Some(name_idx["navy cap booster 400"]);
    let booster_400 = engine.calculate(&fit);
    let delta_400 = booster_400.capacitor.peak_delta_gjs - booster_off.capacitor.peak_delta_gjs;
    assert!(
        (delta_400 - (1200.0 / 46.0)).abs() < 0.2,
        "Active Medium Cap Booster II (3x Navy 400, 12s cycle, 10s reload) should add ~26.09 GJ/s, got {:.2}",
        delta_400
    );

    // Heavy Capacitor Booster II + Cap Booster 3200 (120 m3 holds 1x 64 m3 charge, 12s cycle + 10s reload => +145.45 GJ/s)
    let mut nag = FitState::new(name_idx["naglfar"], "Naglfar Cap Booster");
    nag.modules = vec![
        mk(name_idx["multispectrum shield hardener ii"], SlotType::Mid, ModuleState::Active, None),
        mk(
            name_idx["heavy capacitor booster ii"],
            SlotType::Mid,
            ModuleState::Online,
            Some(name_idx["cap booster 3200"]),
        ),
    ];
    let nag_off = engine.calculate(&nag);
    nag.modules[1].state = ModuleState::Active;
    let nag_on = engine.calculate(&nag);
    let nag_gain = nag_on.capacitor.peak_delta_gjs - nag_off.capacitor.peak_delta_gjs;
    assert!(
        (nag_gain - (3200.0 / 22.0)).abs() < 0.5,
        "Active Heavy Cap Booster II (1x 3200, 12s + 10s reload) should add ~145.45 GJ/s, got {:.2}",
        nag_gain
    );
}

#[test]
fn verify_hulk_mining_yield_crystals_and_drones() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web-ui/public/sde/sde-3857798.bin.zst");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
    let name_idx = sde.build_name_index();
    let engine = DogmaEngine::new(sde);

    let mk = |tid: u32, slot: SlotType, state: ModuleState, cid: Option<u32>| FittedModule {
        type_id: tid,
        slot,
        state,
        charge_type_id: cid,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    };

    // Hulk with 2x Modulated Strip Miner II + 3x Mining Laser Upgrade II + 5x Mining Drone II
    let mut hulk = FitState::new(name_idx["hulk"], "Hulk Yield Test");
    hulk.modules = vec![
        mk(name_idx["modulated strip miner ii"], SlotType::High, ModuleState::Active, None),
        mk(name_idx["modulated strip miner ii"], SlotType::High, ModuleState::Active, None),
        mk(name_idx["mining laser upgrade ii"], SlotType::Low, ModuleState::Online, None),
        mk(name_idx["mining laser upgrade ii"], SlotType::Low, ModuleState::Online, None),
        mk(name_idx["mining laser upgrade ii"], SlotType::Low, ModuleState::Online, None),
    ];
    hulk.drones = vec![eve_dogma_core::FittedDrone {
        type_id: name_idx["mining drone ii"],
        quantity: 5,
        active_count: 5,
    }];

    let bare = engine.calculate(&hulk);
    assert!(bare.mining.miner_yield_m3s > 20.0, "Bare Hulk strip miners should yield >20 m³/s, got {:.2}", bare.mining.miner_yield_m3s);
    assert!(bare.mining.drone_yield_m3s > 3.0, "5x Mining Drone II should yield >3 m³/s, got {:.2}", bare.mining.drone_yield_m3s);
    assert!((bare.mining.total_yield_m3s - (bare.mining.miner_yield_m3s + bare.mining.drone_yield_m3s)).abs() < 1e-6);
    assert!(bare.module_stats[0].misc_info.ends_with("m³/s"));

    // Load Type A II crystals: big yield increase + higher drain with residue
    let cry_a2 = name_idx["simple asteroid mining crystal type a ii"];
    hulk.modules[0].charge_type_id = Some(cry_a2);
    hulk.modules[1].charge_type_id = Some(cry_a2);
    let with_a2 = engine.calculate(&hulk);
    assert!(
        with_a2.mining.miner_yield_m3s > bare.mining.miner_yield_m3s * 1.6,
        "Type A II crystals must strongly boost mining yield: bare={:.2}, A2={:.2}",
        bare.mining.miner_yield_m3s,
        with_a2.mining.miner_yield_m3s
    );
    assert!(with_a2.mining.miner_drain_m3s > with_a2.mining.miner_yield_m3s);

    // Load Type B II crystals: faster cycle -> even higher m³/s yield AND higher residue drain
    let cry_b2 = name_idx["simple asteroid mining crystal type b ii"];
    hulk.modules[0].charge_type_id = Some(cry_b2);
    hulk.modules[1].charge_type_id = Some(cry_b2);
    let with_b2 = engine.calculate(&hulk);
    assert!(
        with_b2.mining.miner_yield_m3s > with_a2.mining.miner_yield_m3s * 1.15,
        "Type B II crystals must yield faster than Type A II: A2={:.2}, B2={:.2}",
        with_a2.mining.miner_yield_m3s,
        with_b2.mining.miner_yield_m3s
    );
    assert!(
        with_b2.mining.miner_drain_m3s / with_b2.mining.miner_yield_m3s
            > with_a2.mining.miner_drain_m3s / with_a2.mining.miner_yield_m3s,
        "Type B II must have higher residue ratio than Type A II"
    );
}





