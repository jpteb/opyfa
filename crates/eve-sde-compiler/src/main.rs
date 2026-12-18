use anyhow::Result;
use clap::{Parser, Subcommand};
use eve_dogma_core::{SdeBundle, SdeManifestEntry};
use eve_sde_compiler::{
    compile_sqlite_sde,
    jsonl::compile_jsonl_zip,
    sample::{build_sample_sde_equinox, build_sample_sde_revenant},
    upsert_manifest, write_bundle_zstd,
};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "eve-sde-compiler",
    about = "Compile CCP EVE SDE (official JSONL zip or SQLite) into compact versioned .bin.zst bundles and sde-manifest.json"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compile CCP's official Tranquility JSONL zip archive into a stripped .bin.zst bundle
    CompileJsonl {
        /// Path to eve-online-static-data-<build>-jsonl.zip
        #[arg(long)]
        zip: PathBuf,
        /// Output directory (writes sde-<build>.bin.zst and updates sde-manifest.json)
        #[arg(long)]
        out_dir: PathBuf,
        /// Optional human-readable patch label (defaults to "Tranquility <build>")
        #[arg(long)]
        label: Option<String>,
        /// Zstd compression level (1..=22)
        #[arg(long, default_value_t = 15)]
        zstd_level: i32,
    },
    /// Compile a CCP / Fuzzwork SQLite SDE into a stripped .bin.zst bundle
    Compile {
        /// Path to sqlite-latest.sqlite
        #[arg(long)]
        sqlite: PathBuf,
        /// Output directory (writes sde-<build>.bin.zst and updates sde-manifest.json)
        #[arg(long)]
        out_dir: PathBuf,
        /// SDE build number (e.g. 2710450)
        #[arg(long)]
        build: u32,
        /// Human-readable patch label (e.g. "Revenant 22.02")
        #[arg(long)]
        label: String,
        /// Release date YYYY-MM-DD
        #[arg(long)]
        release_date: String,
        /// Zstd compression level (1..=22)
        #[arg(long, default_value_t = 15)]
        zstd_level: i32,
    },
    /// Generate built-in sample SDE bundles (Equinox 22.01 & Revenant 22.02) + sde-manifest.json
    CompileSample {
        /// Output directory
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Inspect an existing compiled .bin.zst SDE bundle
    Inspect {
        /// Path to sde-<build>.bin.zst
        bundle: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::CompileJsonl {
            zip,
            out_dir,
            label,
            zstd_level,
        } => {
            let bundle = compile_jsonl_zip(&zip, label)?;
            let filename = format!("sde-{}.bin.zst", bundle.build);
            let out_file = out_dir.join(&filename);
            let size_bytes = write_bundle_zstd(&bundle, &out_file, zstd_level)?;
            let manifest_path = out_dir.join("sde-manifest.json");
            upsert_manifest(
                &manifest_path,
                SdeManifestEntry {
                    build: bundle.build,
                    label: bundle.label.clone(),
                    release_date: bundle.release_date.clone(),
                    filename,
                    size_bytes,
                    sha256: None,
                    notes: Some(format!(
                        "Official CCP Tranquility SDE ({} types, {} market groups)",
                        bundle.numeric.types.len(),
                        bundle.numeric.market_groups.len()
                    )),
                },
            )?;
            println!(
                "Compiled CCP JSONL SDE {} ({}) -> {} ({:.2} MB, {} types, {} marketGroups, {} effects)",
                bundle.build,
                bundle.label,
                out_file.display(),
                size_bytes as f64 / (1024.0 * 1024.0),
                bundle.numeric.types.len(),
                bundle.numeric.market_groups.len(),
                bundle.numeric.dogma_effects.len()
            );
        }
        Commands::Compile {
            sqlite,
            out_dir,
            build,
            label,
            release_date,
            zstd_level,
        } => {
            let bundle = compile_sqlite_sde(&sqlite, build, label.clone(), release_date.clone())?;
            let filename = format!("sde-{build}.bin.zst");
            let out_file = out_dir.join(&filename);
            let size_bytes = write_bundle_zstd(&bundle, &out_file, zstd_level)?;
            let manifest_path = out_dir.join("sde-manifest.json");
            upsert_manifest(
                &manifest_path,
                SdeManifestEntry {
                    build,
                    label,
                    release_date,
                    filename,
                    size_bytes,
                    sha256: None,
                    notes: None,
                },
            )?;
            println!(
                "Compiled SDE build {} -> {} ({} bytes, {} types, {} effects)",
                bundle.build,
                out_file.display(),
                size_bytes,
                bundle.numeric.types.len(),
                bundle.numeric.dogma_effects.len()
            );
        }
        Commands::CompileSample { out_dir } => {
            let manifest_path = out_dir.join("sde-manifest.json");
            for (bundle, notes) in [
                (
                    build_sample_sde_equinox(),
                    "Sample Equinox 22.01 balance snapshot (compact demo SDE)",
                ),
                (
                    build_sample_sde_revenant(),
                    "Sample Revenant 22.02 balance snapshot (compact demo SDE)",
                ),
            ] {
                let filename = format!("sde-{}.bin.zst", bundle.build);
                let out_file = out_dir.join(&filename);
                let size_bytes = write_bundle_zstd(&bundle, &out_file, 15)?;
                upsert_manifest(
                    &manifest_path,
                    SdeManifestEntry {
                        build: bundle.build,
                        label: bundle.label.clone(),
                        release_date: bundle.release_date.clone(),
                        filename,
                        size_bytes,
                        sha256: None,
                        notes: Some(notes.to_string()),
                    },
                )?;
                println!(
                    "Generated sample SDE {} ({}) -> {} ({} bytes, {} types)",
                    bundle.build,
                    bundle.label,
                    out_file.display(),
                    size_bytes,
                    bundle.numeric.types.len()
                );
            }
        }
        Commands::Inspect { bundle } => {
            let bytes = fs::read(&bundle)?;
            let parsed = SdeBundle::from_zstd_bytes(&bytes)?;
            println!("SDE Build:     {} ({})", parsed.build, parsed.label);
            println!("Released:      {}", parsed.release_date);
            println!("Format Ver:    {}", parsed.format_version);
            println!("Compressed:    {} bytes", bytes.len());
            println!("Types:         {}", parsed.numeric.types.len());
            println!("Groups:        {}", parsed.numeric.groups.len());
            println!("Market Groups: {}", parsed.numeric.market_groups.len());
            println!("Categories:    {}", parsed.numeric.categories.len());
            println!("Attributes:    {}", parsed.numeric.dogma_attributes.len());
            println!("Effects:       {}", parsed.numeric.dogma_effects.len());
        }
    }

    Ok(())
}
