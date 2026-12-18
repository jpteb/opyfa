//! Zero-cloud portable `.zip` library export & import.
//!
//! Exports a ZIP mirroring the user's folder hierarchy with standard `.txt` EFT files
//! PLUS a root `library.json` metadata manifest preserving folders, tags, skill profiles,
//! and custom Abyssal mutaplasmid overrides.
//!
//! Imports cleanly from `library.json` when present, or falls back to scanning `.txt` EFT
//! files and reconstructing folder paths from the ZIP directory tree.

use eve_dogma_core::{FitState, SdeBundle};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{Cursor, Read, Write};
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::eft::{export_eft, parse_eft};

pub const LIBRARY_MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum ZipLibraryError {
    #[error("zip archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Complete portable user fit library serialized into `library.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FitLibrary {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub folders: Vec<String>,
    pub fits: Vec<FitState>,
}

fn default_version() -> u32 {
    LIBRARY_MANIFEST_VERSION
}

/// Result returned when importing a `.zip` archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZipImportResult {
    pub library: FitLibrary,
    /// True if `library.json` was used; false if reconstructed from EFT `.txt` files.
    pub used_manifest: bool,
    pub warnings: Vec<String>,
}

/// Conflict resolution strategy for merging an imported library into existing fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportMergeMode {
    /// Keep existing fits and skip imported fits with identical `(folder, ship_type_id, name)`.
    MergeSkip,
    /// Keep existing fits and append ` (Imported)` to colliding fit names.
    MergeRename,
    /// Replace the existing library entirely with the imported library.
    Replace,
}

/// Export an entire `FitLibrary` to a `.zip` byte buffer containing EFT `.txt` files
/// organized by folder plus a root `library.json` manifest.
pub fn export_library_zip(library: &FitLibrary, sde: &SdeBundle) -> Result<Vec<u8>, ZipLibraryError> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        // 1. Write root `library.json` metadata manifest
        let manifest_json = serde_json::to_vec_pretty(library)?;
        zip.start_file("library.json", options)?;
        zip.write_all(&manifest_json)?;

        // 2. Write each fit as `<folder>/<Hull> - <Fit Name>.txt`
        let mut used_paths = HashSet::new();
        for fit in &library.fits {
            let folder = sanitize_folder(&fit.folder);
            let hull = sanitize_filename(&sde.type_name(fit.ship_type_id));
            let name = sanitize_filename(&fit.name);
            let base_name = if name.is_empty() {
                hull.clone()
            } else {
                format!("{hull} - {name}")
            };

            let mut candidate = if folder.is_empty() {
                format!("{base_name}.txt")
            } else {
                format!("{folder}/{base_name}.txt")
            };
            let mut suffix = 2u32;
            while used_paths.contains(&candidate) {
                candidate = if folder.is_empty() {
                    format!("{base_name} ({suffix}).txt")
                } else {
                    format!("{folder}/{base_name} ({suffix}).txt")
                };
                suffix += 1;
            }
            used_paths.insert(candidate.clone());

            let eft = export_eft(fit, sde);
            zip.start_file(&candidate, options)?;
            zip.write_all(eft.as_bytes())?;
        }

        zip.finish()?;
    }

    Ok(cursor.into_inner())
}

/// Import a `.zip` archive into a `FitLibrary`.
/// Uses `library.json` if present; otherwise parses `.txt` EFT files and reconstructs folders.
pub fn import_library_zip(
    zip_bytes: &[u8],
    sde: &SdeBundle,
) -> Result<ZipImportResult, ZipLibraryError> {
    let reader = Cursor::new(zip_bytes);
    let mut archive = ZipArchive::new(reader)?;
    let mut warnings = Vec::new();

    // First check for `library.json`
    if let Ok(mut file) = archive.by_name("library.json") {
        let mut buf = String::new();
        file.read_to_string(&mut buf)?;
        let library: FitLibrary = serde_json::from_str(&buf)?;
        return Ok(ZipImportResult {
            library,
            used_manifest: true,
            warnings,
        });
    }

    // Fallback: scan all `.txt` EFT files and rebuild folder structure from ZIP paths
    let mut fits = Vec::new();
    let mut folder_set = HashSet::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let path = entry.name()?.replace('\\', "/");
        if !path.to_lowercase().ends_with(".txt") || path.starts_with("__MACOSX/") {
            continue;
        }
        let mut content = String::new();
        if entry.read_to_string(&mut content).is_err() {
            warnings.push(format!("Skipped non-UTF8 file `{path}`"));
            continue;
        }

        let folder = match path.rsplit_once('/') {
            Some((dir, _)) => sanitize_folder(dir),
            None => String::new(),
        };

        match parse_eft(&content, sde) {
            Ok((mut fit, eft_warnings)) => {
                fit.folder = folder.clone();
                if !folder.is_empty() {
                    folder_set.insert(folder);
                }
                for w in eft_warnings {
                    warnings.push(format!("{path}: {w}"));
                }
                fits.push(fit);
            }
            Err(e) => {
                warnings.push(format!("Failed to parse `{path}`: {e}"));
            }
        }
    }

    let mut folders: Vec<String> = folder_set.into_iter().collect();
    folders.sort();

    Ok(ZipImportResult {
        library: FitLibrary {
            version: LIBRARY_MANIFEST_VERSION,
            folders,
            fits,
        },
        used_manifest: false,
        warnings,
    })
}

/// Merge an imported library into an existing library according to `mode`.
pub fn merge_libraries(
    existing: &FitLibrary,
    imported: &FitLibrary,
    mode: ImportMergeMode,
) -> FitLibrary {
    if mode == ImportMergeMode::Replace {
        return imported.clone();
    }

    let mut out = existing.clone();
    let mut folder_set: HashSet<String> = out.folders.iter().cloned().collect();
    for f in &imported.folders {
        if folder_set.insert(f.clone()) {
            out.folders.push(f.clone());
        }
    }

    let mut keys: HashSet<(String, u32, String)> = out
        .fits
        .iter()
        .map(|f| (f.folder.clone(), f.ship_type_id, f.name.to_lowercase()))
        .collect();

    for fit in &imported.fits {
        let key = (fit.folder.clone(), fit.ship_type_id, fit.name.to_lowercase());
        if keys.contains(&key) {
            match mode {
                ImportMergeMode::MergeSkip => continue,
                ImportMergeMode::MergeRename => {
                    let mut cloned = fit.clone();
                    let mut n = 2u32;
                    loop {
                        let candidate = format!("{} (Imported {})", fit.name, n);
                        let ckey = (
                            cloned.folder.clone(),
                            cloned.ship_type_id,
                            candidate.to_lowercase(),
                        );
                        if !keys.contains(&ckey) {
                            cloned.name = candidate;
                            keys.insert(ckey);
                            out.fits.push(cloned);
                            break;
                        }
                        n += 1;
                    }
                }
                ImportMergeMode::Replace => unreachable!(),
            }
        } else {
            keys.insert(key);
            out.fits.push(fit.clone());
        }
    }

    out.folders.sort();
    out
}

fn sanitize_folder(folder: &str) -> String {
    folder
        .replace('\\', "/")
        .split('/')
        .map(sanitize_filename)
        .filter(|s| !s.is_empty() && s != "." && s != "..")
        .collect::<Vec<_>>()
        .join("/")
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}
