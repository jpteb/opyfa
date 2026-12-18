//! Pure Rust EVE fit import/export formats: EFT, EVE DNA, URL-hash (`#fit=...`), and ZIP library.

pub mod dna;
pub mod eft;
pub mod url_hash;
pub mod zip_library;

pub use dna::{export_dna, parse_dna, DnaError};
pub use eft::{export_eft, parse_eft, EftError};
pub use url_hash::{
    decode_share_hash, encode_share_hash, ShareHashError, ShareHashResult,
    DEFAULT_URL_LENGTH_WARN_THRESHOLD,
};
pub use zip_library::{
    export_library_zip, import_library_zip, merge_libraries, FitLibrary, ImportMergeMode,
    ZipImportResult, ZipLibraryError, LIBRARY_MANIFEST_VERSION,
};

#[cfg(test)]
mod tests {
    use super::*;
    use eve_dogma_core::{FitState, FittedDrone, FittedModule, ModuleState, SlotType};
    use eve_sde_compiler::sample::build_sample_sde_revenant;
    use std::collections::BTreeMap;

    fn sample_rifter_fit() -> FitState {
        let mut fit = FitState::new(587, "T2 Brawling Rifter");
        fit.folder = "PVP/Frigates".to_string();
        fit.tags = vec!["solo".to_string(), "fw".to_string()];
        fit.modules = vec![
            FittedModule {
                type_id: 2881,
                slot: SlotType::High,
                state: ModuleState::Active,
                charge_type_id: Some(21898),
                mutaplasmid_overrides: BTreeMap::new(),
                spool_factor: None,
                rah_resists: None,
                rah_auto_adapt: false,
            },
            FittedModule {
                type_id: 5975,
                slot: SlotType::Mid,
                state: ModuleState::Active,
                charge_type_id: None,
                mutaplasmid_overrides: BTreeMap::from([(50, 14.5)]),
                spool_factor: None,
                rah_resists: None,
                rah_auto_adapt: false,
            },
            FittedModule {
                type_id: 2048,
                slot: SlotType::Low,
                state: ModuleState::Online,
                charge_type_id: None,
                mutaplasmid_overrides: BTreeMap::new(),
                spool_factor: None,
                rah_resists: None,
                rah_auto_adapt: false,
            },
            FittedModule {
                type_id: 31059,
                slot: SlotType::Rig,
                state: ModuleState::Online,
                charge_type_id: None,
                mutaplasmid_overrides: BTreeMap::new(),
                spool_factor: None,
                rah_resists: None,
                rah_auto_adapt: false,
            },
        ];
        fit
    }

    #[test]
    fn eft_round_trip() {
        let sde = build_sample_sde_revenant();
        let fit = sample_rifter_fit();
        let eft = export_eft(&fit, &sde);
        assert!(eft.contains("[Rifter, T2 Brawling Rifter]"));
        assert!(eft.contains("200mm AutoCannon II, Republic Fleet EMP S"));

        let (parsed, warnings) = parse_eft(&eft, &sde).unwrap();
        assert!(warnings.is_empty(), "warnings: {warnings:?}");
        assert_eq!(parsed.ship_type_id, 587);
        assert_eq!(parsed.name, "T2 Brawling Rifter");
        assert_eq!(parsed.modules.len(), 4);
        assert_eq!(parsed.modules[0].type_id, 2048); // Low written first in EFT
    }

    #[test]
    fn dna_round_trip() {
        let sde = build_sample_sde_revenant();
        let mut fit = sample_rifter_fit();
        fit.drones.push(FittedDrone {
            type_id: 2456,
            quantity: 3,
            active_count: 3,
        });
        let dna = export_dna(&fit);
        assert!(dna.starts_with("587:"));
        assert!(dna.ends_with("::"));
        let parsed = parse_dna(&dna, &sde).unwrap();
        assert_eq!(parsed.ship_type_id, 587);
        assert_eq!(parsed.modules.len(), 4);
        assert_eq!(parsed.drones.len(), 1);
        assert_eq!(parsed.drones[0].active_count, 0);
    }

    #[test]
    fn url_hash_round_trip_and_length_warning() {
        let fit = sample_rifter_fit();
        let res = encode_share_hash(&fit, 30, None).unwrap();
        assert!(res.hash.starts_with("#fit="));
        assert!(!res.is_long_warning);
        let decoded = decode_share_hash(&res.hash).unwrap();
        assert_eq!(decoded.name, fit.name);
        assert_eq!(decoded.modules[1].mutaplasmid_overrides.get(&50), Some(&14.5));

        // Trigger length warning with a low threshold
        let warned = encode_share_hash(&fit, 30, Some(50)).unwrap();
        assert!(warned.is_long_warning);
    }

    #[test]
    fn zip_library_round_trip_with_manifest_and_eft_fallback() {
        let sde = build_sample_sde_revenant();
        let lib = FitLibrary {
            version: LIBRARY_MANIFEST_VERSION,
            folders: vec!["PVP/Frigates".to_string()],
            fits: vec![sample_rifter_fit()],
        };
        let bytes = export_library_zip(&lib, &sde).unwrap();
        let imported = import_library_zip(&bytes, &sde).unwrap();
        assert!(imported.used_manifest);
        assert_eq!(imported.library.fits.len(), 1);
        assert_eq!(
            imported.library.fits[0].modules[1]
                .mutaplasmid_overrides
                .get(&50),
            Some(&14.5)
        );

        // Now build a ZIP without library.json to test EFT fallback & folder reconstruction
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut cursor);
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("FW/Small/Rifter - Brawl.txt", opts).unwrap();
            use std::io::Write;
            z.write_all(export_eft(&sample_rifter_fit(), &sde).as_bytes())
                .unwrap();
            z.finish().unwrap();
        }
        let fallback = import_library_zip(&cursor.into_inner(), &sde).unwrap();
        assert!(!fallback.used_manifest);
        assert_eq!(fallback.library.fits.len(), 1);
        assert_eq!(fallback.library.fits[0].folder, "FW/Small");
    }
}
