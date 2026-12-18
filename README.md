# opyfa — Client-Side EVE Online Fitting Tool (Pyfa-WASM)

A fast, privacy-first, client-side EVE Online ship fitting tool powered by a pure Rust Dogma calculation engine compiled to WebAssembly (`wasm-bindgen`), paired with a high-density 3-pane desktop / tabbed mobile web interface.

See [`docs/design.md`](docs/design.md) for the full architecture and phased roadmap.

## Workspace Layout

```text
/
├── .github/workflows/
│   ├── ci.yml                # Automated Rust tests, Pyfa oracle regression, WASM & web-ui build
│   └── deploy-pages.yml      # One-click static deployment to GitHub Pages
├── crates/
│   ├── eve-sde-compiler/     # CLI: CCP SDE (official JSONL zip / SQLite) -> ~380 KB postcard+zstd bundle + sde-manifest.json
│   ├── eve-dogma-core/       # Pure Rust: Multi-pass Dogma engine, stacking penalties, cap sim, RAH, spool-up
│   ├── eve-fit-formats/      # Pure Rust: EFT, EVE DNA, #fit=... URL hash, and portable .zip library
│   ├── eve-dogma-wasm/       # Thin wasm-bindgen bridge exposing core & formats to web-ui
│   └── opyfa-sync-server/    # Optional lightweight Cloud Sync API keyed on EVE SSO (character_id, owner_hash)
├── fixtures/
│   └── pyfa-oracle/          # JSON regression fixtures validated within <= 0.01% tolerance
├── scripts/
│   └── fetch-sde.sh          # Fetches & strips latest CCP Tranquility SDE into web-ui/public/sde (gitignored)
└── web-ui/                   # Vite + React + TypeScript 3-pane desktop & tabbed mobile SPA
```

## Easiest Hosting (Static Zero-Backend Deployment)

Because `opyfa` runs 100% in the browser (WASM + static `.bin.zst` SDE bundles + `IndexedDB`), **GitHub Pages** is already pre-configured via `.github/workflows/deploy-pages.yml`:

1. Push `main` to GitHub (`jpteb/opyfa`).
2. Open **Repository Settings → Pages → Build and deployment → Source** and select **GitHub Actions**.
3. Every push to `main` (and a daily 12:00 UTC schedule) automatically fetches CCP's latest Tranquility SDE, strips it down to ~380 KB without bloating Git, builds WASM + `web-ui`, and publishes live at `https://jpteb.github.io/opyfa/`.

Alternatively, deploy `web-ui/dist` to **Cloudflare Pages** or **Netlify** with zero server maintenance.

If you later want opt-in multi-device Cloud Sync (Phase 4), deploy `crates/opyfa-sync-server` (includes a ready-to-use `Dockerfile`) to any container host (Fly.io, Google Cloud Run, Render, or a small VPS) and paste its URL into the **LOCAL / SYNC** modal.

## Local Development

```bash
# 1. Run all Rust tests (including Pyfa oracle regression suite & sync server tests)
cargo test --workspace

# 2. Fetch & compile the latest official CCP Tranquility SDE (gitignored, ~380 KB output)
./scripts/fetch-sde.sh web-ui/public/sde

# 3. Compile WASM bindings
cargo build --release --target wasm32-unknown-unknown -p eve-dogma-wasm
wasm-bindgen target/wasm32-unknown-unknown/release/eve_dogma_wasm.wasm \
  --target web --out-dir web-ui/src/wasm-pkg

# 4. Run web-ui
cd web-ui && pnpm install && pnpm dev

# 5. (Optional) Run local opt-in Cloud Sync server
cargo run -p opyfa-sync-server
```
