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




