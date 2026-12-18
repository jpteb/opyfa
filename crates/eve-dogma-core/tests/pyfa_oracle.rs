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

