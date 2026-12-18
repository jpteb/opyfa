# opyfa — Client-Side EVE Online Fitting Tool (Pyfa-WASM)

A fast, privacy-first, client-side EVE Online ship fitting tool powered by a pure Rust Dogma calculation engine compiled to WebAssembly (`wasm-bindgen`), paired with a high-density 3-pane desktop / tabbed mobile web interface.

See [`docs/design.md`](docs/design.md) for the full architecture and phased roadmap.

## Workspace Layout

```text
/
├── crates/
│   ├── eve-sde-compiler/     # CLI: CCP SDE (SQLite) -> compact postcard+zstd bundle + sde-manifest.json
│   ├── eve-dogma-core/       # Pure Rust: Multi-pass Dogma engine, stacking penalties, cap sim, RAH, spool-up
│   ├── eve-fit-formats/      # Pure Rust: EFT, EVE DNA, #fit=... URL hash, and portable .zip library
│   └── eve-dogma-wasm/       # Thin wasm-bindgen bridge exposing core & formats to web-ui
├── fixtures/
│   └── pyfa-oracle/          # JSON regression fixtures validated within <= 0.01% tolerance
└── web-ui/                   # Vite + React + TypeScript 3-pane desktop & tabbed mobile SPA
```

## Quick Start

### 1. Run Rust tests & Pyfa oracle regression suite

```bash
cargo test --workspace
```

### 2. Compile SDE bundles

Generate the built-in sample SDE bundles (Equinox 22.01 & Revenant 22.02):

```bash
cargo run -p eve-sde-compiler -- compile-sample --out-dir web-ui/public/sde
```

Or compile an official CCP / Fuzzwork SQLite SDE (`sqlite-latest.sqlite`):

```bash
cargo run --release -p eve-sde-compiler -- compile \
  --sqlite path/to/sqlite-latest.sqlite \
  --out-dir web-ui/public/sde \
  --build 2710450 \
  --label "Revenant 22.02" \
  --release-date 2024-11-12
```

### 3. Build WebAssembly bindings

```bash
cargo build --release --target wasm32-unknown-unknown -p eve-dogma-wasm
wasm-bindgen target/wasm32-unknown-unknown/release/eve_dogma_wasm.wasm \
  --target web \
  --out-dir web-ui/src/wasm-pkg
```

### 4. Run the Web UI

```bash
cd web-ui
pnpm install
pnpm dev
```

## Key Features Implemented

- **Pure Rust Dogma Engine (`eve-dogma-core`)**: Strict EVE modifier operation ordering (`PreAssign` → `PreMul`/`PreDiv` → `ModAdd`/`ModSub` → stacking-penalized `PostMul`/`PostDiv`/`PostPercent` → `PostAssign`), stacking exemptions for skills/hulls/charges/implants/subsystems, discrete-event capacitor stability simulation, Reactive Armor Hardener convergence, Triglavian spool-up, Abyssal mutaplasmid attribute overrides, and missing-type graceful degradation.
- **Compact Versioned SDE Pipeline (`eve-sde-compiler`)**: Strips CCP SDE down to fitting-relevant categories, separates numeric engine tables from UI strings, compresses with `postcard` + `zstd`, and maintains `sde-manifest.json`.
- **Portable Formats (`eve-fit-formats`)**: Full EFT & EVE DNA import/export, serverless `#fit=...` compressed URL sharing with 1,800-char length warning safeguard, and one-click `.zip` library export/import (`library.json` manifest + EFT directory tree fallback with Merge/Replace modes).
- **High-Density Web UI (`web-ui`)**: Resizable 3-pane desktop layout (`≥ 1024px`) with keyboard shortcuts (`Ctrl+K` / `/`, `Del`, `Shift+Click` overheat, `Ctrl+C`/`Ctrl+V` EFT), right-click meta-variant swapping, drag-and-drop fitting, SDE Version Switcher, Cross-Version Fit Comparison with inline green/red stat deltas, responsive mobile layout (`< 1024px`) with pinned vitals & bottom tabs, and pluggable `StorageProvider` (`IndexedDB` by default).
