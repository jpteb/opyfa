# Project Design Document: Client-Side EVE Fitting Tool (Working Title: *Pyfa-WASM*)

## 1. Goals & Non-Goals

### Primary Goals

* **Client-Side Execution:** All dogma calculations, static data lookups, fit storage, and EVE ESI interactions run directly in the user's browser.
* **Privacy & Local-First by Default:** No ESI tokens or user fits are required to touch a backend server. Everything persists locally in `IndexedDB` by default.
* **Opt-In Cloud Sync:** A pluggable storage adapter allows users to optionally connect a lightweight backend to sync fits across devices via EVE SSO identity (`publicData` scope only), while keeping any gameplay ESI tokens strictly local.
* **Sub-Millisecond Recalculation:** Core simulation engine written in pure Rust and compiled to WebAssembly (`wasm-bindgen`).
* **Usability Over Aesthetics:** A high-density, keyboard-first, desktop-style 3-pane interface designed for speed and minimal wasted whitespace (modeled after Pyfa's functional density), with a thoughtful responsive layout for mobile screens.
* **Zero External Engine Dependencies:** Clean, modular in-house Rust workspace so updates to CCP's SDE don't depend on archived third-party repos.
* **No Lock-In / Portable Backup & Restore:** One-click client-side `.zip` export and drag-and-drop `.zip` import so users can move their entire fit library between browsers or devices without ever touching cloud sync.
* **SDE Version Switching & Patch Diffing:** Allow users to switch between cached historical/current SDE builds to inspect fittings on different patches, with secondary support for side-by-side cross-version comparison.

### Non-Goals

* Building a flashy marketing UI, social network, or bloated visual card layouts.
* Requiring user accounts or server round-trips for core fitting or sharing (sharing uses URL fragments `#...` by default).
* Supporting every obscure EVE edge case in v0.1 (prioritize data-driven parity for core mechanics first, then expand iteratively using Pyfa test fixtures).

---

## 2. System Architecture & Workspace Layout

A Rust workspace separates pure calculation logic from WASM bindings and CLI tooling, paired with a lightweight frontend shell.

```text
/
├── crates/
│   ├── eve-sde-compiler/     # CLI: CCP SDE (YAML/SQLite) -> compact binary bundle
│   ├── eve-dogma-core/       # Pure Rust: Dogma engine, modifier graph, stats
│   ├── eve-fit-formats/      # Pure Rust: EFT, DNA, XML, URL-hash & ZIP import/export
│   └── eve-dogma-wasm/       # Thin wasm-bindgen wrapper exposing core to JS/TS
├── fixtures/
│   └── pyfa-oracle/          # JSON test cases exported from Pyfa for regression testing
└── web-ui/                   # High-density 3-pane desktop / tabbed mobile SPA + Storage adapters
```

### Data Flow

1. **Boot:** `web-ui` fetches `sde-manifest.json` (listing available build numbers, release dates, and patch labels) and checks `IndexedDB` for the cached binary SDE bundle matching the active version. If missing/outdated, it fetches the static compressed bundle (`sde-<build>.bin.zst`) from static hosting/CDN and caches it locally.
2. **Engine Init:** `web-ui` passes the SDE bytes into `eve-dogma-wasm`, which deserializes them into immutable lookup tables inside WASM memory.
3. **Recalculation Loop:** Any UI action (drag module, toggle overheat, swap skill level, or switch SDE version) sends a lightweight `FitState` diff (or new SDE reference) to WASM. `eve-dogma-core` runs the multi-pass modifier solver and returns a typed `ShipStats` snapshot to update the UI.

---

## 3. Core Component Specifications

### 3.1 `eve-sde-compiler` (Build Pipeline & Table Stripping)

* **Input:** CCP's official Static Data Export (using only fitting-relevant tables and categories).
* **Aggressive Table & Category Stripping:**
  * Retain only: `types` (filtered to fitting-relevant categories: ships, modules, charges, drones, implants, boosters, subsystems, skills—stripping skins, blueprints, station services, lore, and multi-language descriptions), `groups`, `categories`, `marketGroups`, `dogmaAttributes`, `dogmaEffects`, and `typeDogma`.
  * Exclude the entire universe map, NPC agents/corporations, icons, and unused metadata to keep each compressed bundle down to just a few megabytes.
* **Output:** Immutable, versioned binary bundles (`sde-<build>.bin.zst`) serialized with `postcard` or `bincode`, plus an updated `sde-manifest.json` index.
* **Optimization:** Map string names/descriptions to a separate optional localization/UI table so the WASM core only loads dense integer IDs and `f64`/`f32` attribute values.

### 3.2 `eve-dogma-core` (The Calculation Engine)

* **State Representation:**
  * `ItemNode`: Represents a hull, module, charge, drone, implant, booster, subsystem, or character. Stores `type_id`, base attributes, active state (`Offline` / `Online` / `Active` / `Overheated`), and optional mutaplasmid overrides.
  * `Modifier`: Extracted from `dogmaEffects` (`domain`, `func`, `modified_attribute_id`, `modifying_attribute_id`, `operation`, `group_id` or `skill_type_id`).
* **Multi-Pass Calculation Pipeline:**
  1. Reset all dynamic attributes to base SDE values (plus any Abyssal overrides).
  2. Collect active modifiers from all items based on their current state (`Online`/`Active`/`Overheated`).
  3. Apply modifiers in strict EVE operation order:
     * `PreAssign`
     * `PreMul` / `PreDiv`
     * `ModAdd` / `ModSub`
     * `PostMul` / `PostDiv` (grouping and applying stacking penalties where the target attribute is not marked `stackable = true`)
     * `PostPercent` (stacking-penalized)
     * `PostAssign`
  4. Handle special iterative effects (e.g., Reactive Armor Hardener convergence, Triglavian spool-up steps, capacitor stability simulation).
  5. Output `ShipStats` (CPU/PG/Calibration, EHP/Resists per damage profile, DPS/Volley/Alpha, Cap stability, Targeting, Mobility, Drone bandwidth/bay).
* **Missing-Type Graceful Degradation:** When evaluating a fit against an older SDE where a newer `type_id` does not yet exist, flag that slot as unavailable and skip its modifiers instead of crashing.

### 3.3 `eve-fit-formats` (Import, Export & Sharing)

* Pure Rust parsers/serializers for:
  * **EFT** (copy/paste compatibility with Pyfa and EVE client)
  * **EVE DNA** (compact in-game link format)
  * **URL-Safe Compressed Hash Sharing (`#fit=...`):**
    * Fits are serialized, deflated, and base64url-encoded directly into the URL fragment so sharing requires no server.
    * **Length Warning Safeguard:** When the user clicks **Share**, check the resulting URL length. If the link exceeds safe chat/bookmark thresholds (\~1,800–2,000 characters, e.g., a Rorqual packed with Abyssal modules or dozens of distinct drones), display a clear warning noting that the URL is exceptionally long and may be truncated or rejected by apps like Discord or older bookmarks, and offer one-click **Copy EFT** as an alternative.
  * **Full Library ZIP Export & Import (Zero-Cloud Portability):**
    * **Export (`.zip`):** A one-click **"Export All Fits (.zip)"** action generated entirely client-side (via Rust's `zip` crate in WASM or a lightweight JS zip utility). Mirrors the user's folder hierarchy (e.g., `/PVP/Frigates/Rifter - T2 Blaster.txt`, `/Mining/Rorqual - Ice.txt`) using standard EFT format files, plus a root `library.json` metadata manifest to preserve folders, tags, and custom Abyssal mutations.
    * **Import (`.zip`):** A simple **"Import Library (.zip)"** button and drag-and-drop zone processed 100% client-side. If `library.json` is present, it restores full metadata (tags, Abyssal mutations, folder structure) cleanly; otherwise, it falls back to parsing any `.txt` EFT files inside the archive and recreating folders from the ZIP directory tree. Prompts the user to choose **Merge** (skip/rename duplicates) or **Replace** before writing to `IndexedDB`.

### 3.4 `web-ui` (High-Density Desktop & Thoughtful Mobile UX)

#### Desktop Layout (`≥ 1024px`)

Resizable 3-pane desktop shell occupying 100% of the viewport (`100vw x 100vh`), zero decorative cards or oversized padding:

* **Left Pane:** Fast virtualized tree/search browser (Ships, Modules by slot, Implants, Boosters, Fits folder). Instant fuzzy filtering.
* **Center Pane:** Compact tabular fitting grid (High / Mid / Low / Rig / Subsystem / Drone / Charge rows). Inline toggles for Active/Online/Offline/Overheated states, right-click context menu for meta-variant swapping, and drag-and-drop.
* **Right Pane:** Tight, scannable stat readouts (Fitting bars, Offense/DPS, Defense/EHP, Capacitor, Targeting, Navigation, Misc).
* **SDE Version Switcher (Toolbar):** Compact dropdown showing the active SDE build/patch label. Switching downloads the selected bundle on demand (cached in `IndexedDB`) and immediately recalculates the open fit.
* **Cross-Version Fit Comparison (Secondary Feature):** Optional **"Compare vs. SDE"** toggle that evaluates the active `FitState` against two cached SDE bundles simultaneously and displays inline green/red deltas on DPS, EHP, resists, CPU, PG, and cap stability.
* **Keyboard-First Workflow:** Quick-search (`Ctrl+K` / `/`), delete slot item (`Del`), toggle overheat (`Shift+Click` or hotkey), copy/paste EFT directly (`Ctrl+C`/`Ctrl+V`).

#### Mobile Layout (`< 1024px` — Secondary, Deliberate Design)

Because Pyfa-style density does not shrink cleanly onto narrow viewports, the mobile shell adapts the interaction model rather than squeezing three columns side by side:

* **Persistent Compact Header (Pinned Vitals):** Keeps critical fitting feedback visible while editing—CPU/PG bars plus compact EHP / DPS / Cap readouts—so users never have to flip tabs just to see if a module fits.
* **Single-Pane Tabbed Workspace:** Sticky bottom navigation bar switching between **\[Browse\]**, **\[Fit\]**, and **\[Stats\]**.
* **Touch-Friendly Controls:** Replace desktop hover tooltips, right-click menus, and drag-and-drop with tap-to-inspect rows, swipe actions or a bottom-sheet action drawer (Toggle State / Swap Meta / Mutate / Delete), and comfortable tap targets without resorting to bloated card layouts.

---

## 4. Storage, Auth & Sync Architecture

### Storage Adapter Interface

The frontend interacts exclusively with an abstract `StorageProvider` interface:

* **`LocalStorageProvider` (Default):** Stores fits, folders, character profiles, cached SDE bundles, and settings in `IndexedDB`. Zero network requests.
* **`CloudStorageProvider` (Opt-In):** Syncs fit JSON payloads and folder structures to a lightweight backend API using last-write-wins or revision-based conflict resolution.

### Cloud Sync Identity (Minimal EVE SSO)

* Users who opt in to cloud sync authenticate via EVE SSO requesting **only the `publicData` scope**.
* The backend database keys user records strictly on the verified pair of **Character ID + Owner Hash** (`character_id` + `character_owner_hash`).
* No emails, passwords, or extended gameplay scopes are required or stored by the sync service. *(Note: Because the owner hash changes if a character is transferred to a new account, this cleanly prevents a previous owner from retaining access to synced fits after a character transfer.)*

### Local-Only Gameplay ESI Integration (OAuth 2.0 PKCE)

* Separate from cloud sync identity, any optional ESI access for reading character skills, implants, or in-game fittings uses CCP's **Authorization Code Flow with PKCE** directly from the browser (no client secret required).
* Gameplay ESI access and refresh tokens remain **exclusively in `IndexedDB`** and are explicitly excluded from cloud sync.
* Requests go straight from the browser to `esi.evetech.net`.

---

## 5. Testing & Parity Strategy

* **Pyfa as the Oracle:** Maintain a `/fixtures/pyfa-oracle/` directory containing \~50–100 diverse fits (T1/T2 frigates, T3Cs, marauders, logi, spool ships, projected webs/neuts, fleet bursts) paired with JSON snapshots of Pyfa's exact calculated stats.
* **Automated CI Regression:** `cargo test -p eve-dogma-core` validates every fixture within a strict floating-point tolerance (e.g., `<= 0.01%`), making it safe to refactor or update SDE versions without silently breaking math.

---

## 6. Phased Rollout Roadmap

1. **Phase 1 — Pipeline & Core Math:** Build `eve-sde-compiler` (with table/category stripping and versioned manifests) and the minimum viable `eve-dogma-core` (hull + skills + high/mid/low/rig modules + stacking penalties). Validate against the first 10 Pyfa fixtures.
2. **Phase 2 — WASM Bridge & Barebones UI:** Compile `eve-dogma-wasm`, build the 3-pane dense desktop shell, wire up `eve-fit-formats` (EFT import/export, URL hash sharing with length warning, and round-trip `.zip` library export/import), and persist to `IndexedDB`.
3. **Phase 3 — Advanced Mechanics, SDE Switcher, Mobile Shell & Local ESI:** Add drones, implants, boosters, overheat, capacitor simulation, reactive hardeners, spool-up, the **SDE Version Switcher** (with graceful missing-type handling), the responsive mobile tabbed layout with pinned vitals, and client-side PKCE ESI login.
4. **Phase 4 — Opt-In Cloud Sync & Secondary Polish:** Implement the `CloudStorageProvider` toggle using EVE SSO (`publicData`, Character ID + Owner Hash), **Cross-Version Fit Comparison** (side-by-side stat deltas between two SDE bundles), general side-by-side fit comparison, and Abyssal mutaplasmid sliders.