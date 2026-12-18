//! Generates the initial 11 Pyfa-oracle regression fixtures in `fixtures/pyfa-oracle/`.
//! Run once with `cargo run -p eve-dogma-core --example generate_oracle_fixtures` and
//! inspect every number before committing to git.

use eve_dogma_core::{
    DamageProfile, DogmaEngine, FitState, FitWarning, FittedAugmentation, FittedDrone,
    FittedModule, ModuleState, SdeBundle, SkillProfile, SlotType,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize)]
struct OracleFixture {
    id: String,
    description: String,
    sde_build: u32,
    fit: FitState,
    expected: ExpectedStats,
}

#[derive(Serialize)]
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
    missing_type_warnings: usize,
}

fn m(type_id: u32, slot: SlotType, state: ModuleState, charge: Option<u32>) -> FittedModule {
    FittedModule {
        type_id,
        slot,
        state,
        charge_type_id: charge,
        mutaplasmid_overrides: BTreeMap::new(),
        spool_factor: None,
        rah_resists: None,
        rah_auto_adapt: false,
    }
}

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("pyfa-oracle");

    let mut engines = HashMap::new();
    for build in [2548210u32, 2710450u32] {
        let bytes = fs::read(dir.join("sde").join(format!("sde-{build}.bin.zst"))).unwrap();
        let sde = SdeBundle::from_zstd_bytes(&bytes).unwrap();
        engines.insert(build, DogmaEngine::new(sde));
    }

    let cases: Vec<(&str, &str, u32, FitState)> = vec![
        // 1. Rifter T2 AC Brawl (Revenant)
        (
            "01_rifter_ac_brawl",
            "T2 Autocannon Rifter with 2x Gyrostabilizer II (stacking penalty), 400mm Plate, DCU, and Trimarks",
            2710450,
            {
                let mut f = FitState::new(587, "T2 AC Brawl Rifter");
                f.modules = vec![
                    m(2881, SlotType::High, ModuleState::Active, Some(21898)),
                    m(2881, SlotType::High, ModuleState::Active, Some(21898)),
                    m(2881, SlotType::High, ModuleState::Active, Some(21898)),
                    m(5975, SlotType::Mid, ModuleState::Active, None),
                    m(3242, SlotType::Mid, ModuleState::Active, None),
                    m(527, SlotType::Mid, ModuleState::Active, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(20353, SlotType::Low, ModuleState::Online, None),
                    m(519, SlotType::Low, ModuleState::Online, None),
                    m(519, SlotType::Low, ModuleState::Online, None),
                    m(31059, SlotType::Rig, ModuleState::Online, None),
                    m(31059, SlotType::Rig, ModuleState::Online, None),
                    m(31620, SlotType::Rig, ModuleState::Online, None),
                ];
                f
            },
        ),
        // 2. Rifter Overheated
        (
            "02_rifter_overheated",
            "Overheated T2 Autocannon Rifter verifying overload RoF and AB speed boost",
            2710450,
            {
                let mut f = FitState::new(587, "Overheated Rifter");
                f.modules = vec![
                    m(2881, SlotType::High, ModuleState::Overheated, Some(12614)),
                    m(2881, SlotType::High, ModuleState::Overheated, Some(12614)),
                    m(2881, SlotType::High, ModuleState::Overheated, Some(12614)),
                    m(5975, SlotType::Mid, ModuleState::Overheated, None),
                    m(3242, SlotType::Mid, ModuleState::Active, None),
                    m(527, SlotType::Mid, ModuleState::Active, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(20353, SlotType::Low, ModuleState::Online, None),
                    m(519, SlotType::Low, ModuleState::Online, None),
                    m(3520, SlotType::Low, ModuleState::Overheated, None),
                ];
                f
            },
        ),
        // 3. Tristan Kite Drones
        (
            "03_tristan_kite_drones",
            "Kiting Drone Tristan with 5x Hobgoblin II, 2x DDA II, 5MN MWD, and Nanofiber",
            2710450,
            {
                let mut f = FitState::new(593, "Kite Tristan");
                f.modules = vec![
                    m(5973, SlotType::Mid, ModuleState::Active, None),
                    m(3244, SlotType::Mid, ModuleState::Active, None),
                    m(3831, SlotType::Mid, ModuleState::Online, None),
                    m(33844, SlotType::Low, ModuleState::Online, None),
                    m(33844, SlotType::Low, ModuleState::Online, None),
                    m(2605, SlotType::Low, ModuleState::Online, None),
                    m(31177, SlotType::Rig, ModuleState::Online, None),
                    m(31718, SlotType::Rig, ModuleState::Online, None),
                ];
                f.drones = vec![FittedDrone {
                    type_id: 2456,
                    quantity: 8,
                    active_count: 5,
                }];
                f
            },
        ),
        // 4. Merlin Shield Blaster
        (
            "04_merlin_shield_blaster",
            "Caldari Shield Blaster Merlin with Light Ion Blaster II + Void S + MSE + Hardener",
            2710450,
            {
                let mut f = FitState::new(603, "Blaster Merlin");
                f.modules = vec![
                    m(3170, SlotType::High, ModuleState::Active, Some(12625)),
                    m(3170, SlotType::High, ModuleState::Active, Some(12625)),
                    m(3170, SlotType::High, ModuleState::Active, Some(12625)),
                    m(5975, SlotType::Mid, ModuleState::Active, None),
                    m(3831, SlotType::Mid, ModuleState::Online, None),
                    m(2281, SlotType::Mid, ModuleState::Active, None),
                    m(3242, SlotType::Mid, ModuleState::Active, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(10190, SlotType::Low, ModuleState::Online, None),
                    m(10190, SlotType::Low, ModuleState::Online, None),
                    m(31718, SlotType::Rig, ModuleState::Online, None),
                    m(31718, SlotType::Rig, ModuleState::Online, None),
                ];
                f
            },
        ),
        // 5. Thrasher 7-Gun Destroyer
        (
            "05_thrasher_ac_destroyer",
            "7x 200mm AutoCannon II Thrasher with Gyros and Shield Extender",
            2710450,
            {
                let mut f = FitState::new(16242, "Solo Thrasher");
                f.modules = vec![
                    m(2881, SlotType::High, ModuleState::Active, Some(12612)),
                    m(2881, SlotType::High, ModuleState::Active, Some(12612)),
                    m(2881, SlotType::High, ModuleState::Active, Some(12612)),
                    m(2881, SlotType::High, ModuleState::Active, Some(12612)),
                    m(2881, SlotType::High, ModuleState::Active, Some(12612)),
                    m(2881, SlotType::High, ModuleState::Active, Some(12612)),
                    m(2881, SlotType::High, ModuleState::Active, Some(12612)),
                    m(5973, SlotType::Mid, ModuleState::Active, None),
                    m(3831, SlotType::Mid, ModuleState::Online, None),
                    m(3242, SlotType::Mid, ModuleState::Active, None),
                    m(519, SlotType::Low, ModuleState::Online, None),
                    m(519, SlotType::Low, ModuleState::Online, None),
                    m(31718, SlotType::Rig, ModuleState::Online, None),
                    m(31620, SlotType::Rig, ModuleState::Online, None),
                ];
                f
            },
        ),
        // 6. Caracal RLML Kite
        (
            "06_caracal_rlml_kite",
            "Caldari RLML Caracal with 5x RLML II, 50MN MWD, LSE II, and 3x BCS II",
            2710450,
            {
                let mut f = FitState::new(621, "RLML Kite Caracal");
                f.modules = vec![
                    m(2410, SlotType::High, ModuleState::Active, Some(2629)),
                    m(2410, SlotType::High, ModuleState::Active, Some(2629)),
                    m(2410, SlotType::High, ModuleState::Active, Some(2629)),
                    m(2410, SlotType::High, ModuleState::Active, Some(2629)),
                    m(2410, SlotType::High, ModuleState::Active, Some(2629)),
                    m(5945, SlotType::Mid, ModuleState::Active, None),
                    m(3841, SlotType::Mid, ModuleState::Online, None),
                    m(3841, SlotType::Mid, ModuleState::Online, None),
                    m(2281, SlotType::Mid, ModuleState::Active, None),
                    m(3244, SlotType::Mid, ModuleState::Active, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(22291, SlotType::Low, ModuleState::Online, None),
                    m(22291, SlotType::Low, ModuleState::Online, None),
                    m(22291, SlotType::Low, ModuleState::Online, None),
                    m(31724, SlotType::Rig, ModuleState::Online, None),
                    m(31724, SlotType::Rig, ModuleState::Online, None),
                ];
                f.drones = vec![FittedDrone {
                    type_id: 2488,
                    quantity: 2,
                    active_count: 2,
                }];
                f
            },
        ),
        // 7. Vexor Armor RAH Drones
        (
            "07_vexor_armor_rah",
            "Armor Vexor with Reactive Armor Hardener converging on Explosive-heavy profile + Hammerhead II",
            2710450,
            {
                let mut f = FitState::new(626, "Armor RAH Vexor");
                f.damage_profile = DamageProfile {
                    em: 0.1,
                    thermal: 0.1,
                    kinetic: 0.2,
                    explosive: 0.6,
                };
                f.modules = vec![
                    m(12265, SlotType::High, ModuleState::Active, None),
                    m(5945, SlotType::Mid, ModuleState::Active, None),
                    m(3242, SlotType::Mid, ModuleState::Active, None),
                    m(527, SlotType::Mid, ModuleState::Active, None),
                    m(2032, SlotType::Mid, ModuleState::Online, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(20351, SlotType::Low, ModuleState::Online, None),
                    m(11269, SlotType::Low, ModuleState::Online, None),
                    m(4405, SlotType::Low, ModuleState::Active, None),
                    m(3530, SlotType::Low, ModuleState::Active, None),
                    m(31065, SlotType::Rig, ModuleState::Online, None),
                    m(31065, SlotType::Rig, ModuleState::Online, None),
                ];
                f.drones = vec![FittedDrone {
                    type_id: 2185,
                    quantity: 5,
                    active_count: 5,
                }];
                f
            },
        ),
        // 8. Vedmak Max Spool + Implants + Exile Booster
        (
            "08_vedmak_spool_max",
            "Triglavian Vedmak at 100% spool with Entropic Radiation Sinks, implants, and Exile booster",
            2710450,
            {
                let mut f = FitState::new(47270, "Max-Spool Vedmak");
                let mut gun = m(47281, SlotType::High, ModuleState::Active, Some(47911));
                gun.spool_factor = Some(1.0);
                f.modules = vec![
                    gun,
                    m(5945, SlotType::Mid, ModuleState::Active, None),
                    m(3244, SlotType::Mid, ModuleState::Active, None),
                    m(2032, SlotType::Mid, ModuleState::Online, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(47908, SlotType::Low, ModuleState::Online, None),
                    m(47908, SlotType::Low, ModuleState::Online, None),
                    m(11269, SlotType::Low, ModuleState::Online, None),
                    m(3530, SlotType::Low, ModuleState::Active, None),
                    m(2605, SlotType::Low, ModuleState::Online, None),
                    m(31065, SlotType::Rig, ModuleState::Online, None),
                ];
                f.implants = vec![
                    FittedAugmentation { type_id: 20499, active: true },
                    FittedAugmentation { type_id: 13255, active: true },
                ];
                f.boosters = vec![FittedAugmentation { type_id: 9944, active: true }];
                f
            },
        ),
        // 9. Drake Passive Shield Battlecruiser
        (
            "09_drake_shield_bc",
            "Caldari Drake with 6x HML II, 3x LSE II, 2x Multispectrum Shield Hardener II (stacking resists)",
            2710450,
            {
                let mut f = FitState::new(24698, "Shield Tank Drake");
                f.skills = SkillProfile::all_iv();
                f.modules = vec![
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(3841, SlotType::Mid, ModuleState::Online, None),
                    m(3841, SlotType::Mid, ModuleState::Online, None),
                    m(3841, SlotType::Mid, ModuleState::Online, None),
                    m(2281, SlotType::Mid, ModuleState::Active, None),
                    m(2281, SlotType::Mid, ModuleState::Active, None),
                    m(5945, SlotType::Mid, ModuleState::Active, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(22291, SlotType::Low, ModuleState::Online, None),
                    m(22291, SlotType::Low, ModuleState::Online, None),
                    m(1405, SlotType::Low, ModuleState::Online, None),
                    m(31724, SlotType::Rig, ModuleState::Online, None),
                    m(31724, SlotType::Rig, ModuleState::Online, None),
                    m(31724, SlotType::Rig, ModuleState::Online, None),
                ];
                f
            },
        ),
        // 10. Tengu T3C with 4 Subsystems + Active Shield Booster + Blue Pill
        (
            "10_tengu_t3c_subsystems",
            "Tengu Strategic Cruiser with all 4 subsystems, 6x HML II, Large Shield Booster II, and Blue Pill",
            2710450,
            {
                let mut f = FitState::new(29984, "PVE HML Tengu");
                f.modules = vec![
                    m(45601, SlotType::Subsystem, ModuleState::Online, None),
                    m(45590, SlotType::Subsystem, ModuleState::Online, None),
                    m(45610, SlotType::Subsystem, ModuleState::Online, None),
                    m(45622, SlotType::Subsystem, ModuleState::Online, None),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(2404, SlotType::High, ModuleState::Active, Some(2621)),
                    m(10842, SlotType::Mid, ModuleState::Active, None),
                    m(2281, SlotType::Mid, ModuleState::Active, None),
                    m(2281, SlotType::Mid, ModuleState::Active, None),
                    m(2032, SlotType::Mid, ModuleState::Online, None),
                    m(2032, SlotType::Mid, ModuleState::Online, None),
                    m(5945, SlotType::Mid, ModuleState::Online, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                    m(22291, SlotType::Low, ModuleState::Online, None),
                    m(22291, SlotType::Low, ModuleState::Online, None),
                    m(1405, SlotType::Low, ModuleState::Online, None),
                    m(31378, SlotType::Rig, ModuleState::Online, None),
                    m(31378, SlotType::Rig, ModuleState::Online, None),
                ];
                f.implants = vec![FittedAugmentation { type_id: 13209, active: true }];
                f.boosters = vec![FittedAugmentation { type_id: 9947, active: true }];
                f
            },
        ),
        // 11. Missing-Type Graceful Degradation (Revenant-only module on Equinox 22.01 SDE)
        (
            "11_missing_type_degradation",
            "Caracal with Revenant-only Thukker Compact Shield Extender (85001) evaluated on Equinox 22.01 SDE",
            2548210,
            {
                let mut f = FitState::new(621, "Cross-Patch Caracal");
                f.modules = vec![
                    m(2410, SlotType::High, ModuleState::Active, Some(27361)),
                    m(2410, SlotType::High, ModuleState::Active, Some(27361)),
                    m(85001, SlotType::Mid, ModuleState::Online, None), // Missing in 2548210!
                    m(3841, SlotType::Mid, ModuleState::Online, None),
                    m(2048, SlotType::Low, ModuleState::Online, None),
                ];
                f
            },
        ),
    ];

    for (id, desc, build, fit) in cases {
        let stats = engines[&build].calculate(&fit);
        let missing_count = stats
            .warnings
            .iter()
            .filter(|w| matches!(w, FitWarning::MissingType { .. }))
            .count();

        let fixture = OracleFixture {
            id: id.to_string(),
            description: desc.to_string(),
            sde_build: build,
            fit,
            expected: ExpectedStats {
                cpu_used: stats.fitting.cpu_used,
                cpu_output: stats.fitting.cpu_output,
                power_used: stats.fitting.power_used,
                power_output: stats.fitting.power_output,
                total_dps: stats.offense.total_dps,
                total_volley: stats.offense.total_volley,
                total_ehp: stats.defense.total_ehp,
                shield_ehp: stats.defense.shield.ehp,
                armor_ehp: stats.defense.armor.ehp,
                hull_ehp: stats.defense.hull.ehp,
                max_velocity_ms: stats.navigation.max_velocity_ms,
                align_time_s: stats.navigation.align_time_s,
                cap_stable: stats.capacitor.stable,
                missing_type_warnings: missing_count,
            },
        };

        let out_path = dir.join(format!("{id}.json"));
        fs::write(&out_path, serde_json::to_string_pretty(&fixture).unwrap()).unwrap();
        println!(
            "{id}: DPS={:.1}, EHP={:.0}, Vel={:.1} m/s, Align={:.2}s, CapStable={}, Missing={}",
            stats.offense.total_dps,
            stats.defense.total_ehp,
            stats.navigation.max_velocity_ms,
            stats.navigation.align_time_s,
            stats.capacitor.stable,
            missing_count
        );
    }
}
