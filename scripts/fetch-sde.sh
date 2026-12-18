#!/usr/bin/env bash
set -euo pipefail

# Fetch and compile the latest N (default 5) official CCP Tranquility JSONL SDEs
# into compact (~390 KB each) .bin.zst bundles + sde-manifest.json, and publish a
# lightweight sde-catalog.json indexing older historical Fuzzwork SDE dumps
# (2019-11 onward) that users can download & preprocess on demand in the browser.
#
# Usage:
#   ./scripts/fetch-sde.sh [out_dir]
# Optional env:
#   EXISTING_SDE_BASE_URL - Live Pages /sde URL to preserve previous compiled builds
#   MAX_SDE_BUILDS        - Number of recent pre-compiled builds to retain (default: 5)

OUT_DIR="${1:-web-ui/public/sde}"
MAX_BUILDS="${MAX_SDE_BUILDS:-5}"
CCP_META_URL="https://developers.eveonline.com/static-data/tranquility/latest.jsonl"
CCP_BUILD_ZIP_BASE="https://developers.eveonline.com/static-data/tranquility"
CCP_LATEST_ZIP_URL="https://developers.eveonline.com/static-data/eve-online-static-data-latest-jsonl.zip"
FUZZWORK_INDEX_URL="https://www.fuzzwork.co.uk/dump/"
FUZZWORK_OLD_URL="https://www.fuzzwork.co.uk/dump/old/"

mkdir -p "$OUT_DIR"

echo "Checking latest CCP Tranquility SDE build..."
LATEST_JSON="$(curl -fsSL --retry 3 "$CCP_META_URL")"
LATEST_BUILD="$(printf '%s\n' "$LATEST_JSON" | jq -r '.buildNumber')"
RELEASE_DATE="$(printf '%s\n' "$LATEST_JSON" | jq -r '.releaseDate')"
echo "Latest CCP Tranquility SDE: build ${LATEST_BUILD} (${RELEASE_DATE})"

# 1. Carry over previously compiled real Tranquility builds (>= 3000000)
#    from the currently deployed GitHub Pages site (if provided) so CI avoids
#    re-downloading & re-compiling builds that already exist.
if [[ -n "${EXISTING_SDE_BASE_URL:-}" ]]; then
  LIVE_MANIFEST="$(mktemp)"
  if curl -fsSL "${EXISTING_SDE_BASE_URL}/sde-manifest.json" -o "$LIVE_MANIFEST" 2>/dev/null; then
    echo "Found existing deployed sde-manifest.json; preserving compiled Tranquility builds..."
    KEPT_BUILDS="[]"
    while IFS= read -r entry; do
      b="$(printf '%s' "$entry" | jq -r '.build')"
      f="$(printf '%s' "$entry" | jq -r '.filename')"
      # Skip legacy synthetic sample builds (< 3000000)
      if (( b < 3000000 )); then
        continue
      fi
      if [[ -f "${OUT_DIR}/${f}" ]] || curl -fsSL --retry 2 "${EXISTING_SDE_BASE_URL}/${f}" -o "${OUT_DIR}/${f}" 2>/dev/null; then
        norm_entry="$(printf '%s' "$entry" | jq 'if (.release_date // "") != "" and (.label | test("^Tranquility [0-9]{4}-[0-9]{2}$")) then .label = "Tranquility \(.release_date)" else . end')"
        KEPT_BUILDS="$(printf '%s' "$KEPT_BUILDS" | jq --argjson e "$norm_entry" '. + [$e]')"
        echo "  Preserved build ${b} (${f})"
      fi
    done < <(jq -c '.builds[]' "$LIVE_MANIFEST")

    if [[ "$(printf '%s' "$KEPT_BUILDS" | jq 'length')" -gt 0 ]]; then
      printf '%s' "$KEPT_BUILDS" | jq 'sort_by(-.build) | {latest_build: .[0].build, builds: .}' > "${OUT_DIR}/sde-manifest.json"
    fi
  fi
  rm -f "$LIVE_MANIFEST"
fi

# Normalize any legacy labels already present in local OUT_DIR/sde-manifest.json
if [[ -f "${OUT_DIR}/sde-manifest.json" ]]; then
  TMP_MF="$(mktemp)"
  jq '.builds |= map(if (.release_date // "") != "" and (.label | test("^Tranquility [0-9]{4}-[0-9]{2}$")) then .label = "Tranquility \(.release_date)" else . end)' \
    "${OUT_DIR}/sde-manifest.json" > "$TMP_MF"
  mv "$TMP_MF" "${OUT_DIR}/sde-manifest.json"
  chmod 644 "${OUT_DIR}/sde-manifest.json"
fi

# 2. Fetch Fuzzwork directory listings (both recent 2026+ builds and 2019–2025 old/ archive)
#    to discover recent build IDs AND generate sde-catalog.json for on-demand older SDE loading.
FUZZ_NEW_HTML=""
FUZZ_OLD_HTML=""
if FUZZ_NEW_HTML="$(curl -fsSL --retry 2 --max-time 15 "$FUZZWORK_INDEX_URL" 2>/dev/null)"; then
  :
else
  echo "Warning: could not fetch Fuzzwork index (${FUZZWORK_INDEX_URL})."
fi
if FUZZ_OLD_HTML="$(curl -fsSL --retry 2 --max-time 15 "$FUZZWORK_OLD_URL" 2>/dev/null)"; then
  :
else
  echo "Warning: could not fetch Fuzzwork old/ index (${FUZZWORK_OLD_URL})."
fi

# Generate sde-catalog.json (2019-11 onward, where full modifierInfo exists)
TMP_NEW_HTML="$(mktemp)"
TMP_OLD_HTML="$(mktemp)"
printf '%s' "$FUZZ_NEW_HTML" > "$TMP_NEW_HTML"
printf '%s' "$FUZZ_OLD_HTML" > "$TMP_OLD_HTML"

python3 - "$TMP_NEW_HTML" "$TMP_OLD_HTML" "${OUT_DIR}/sde-catalog.json" "$FUZZWORK_INDEX_URL" "$FUZZWORK_OLD_URL" <<'PYEOF'
import datetime, json, re, sys

new_html_path, old_html_path, out_path, new_base, old_base = sys.argv[1:6]
with open(new_html_path, "r", encoding="utf-8", errors="ignore") as f:
    new_html = f.read()
with open(old_html_path, "r", encoding="utf-8", errors="ignore") as f:
    old_html = f.read()

entries = []
seen_keys = set()

# Recent 2026+ builds: href="3857798_20261217_124503/"
for folder, build_s, ymd in sorted(
    set(re.findall(r'href="((\d+)_(\d{8})_\d+/)"', new_html)),
    key=lambda x: int(x[1]),
    reverse=True,
):
    build = int(build_s)
    if build < 3000000 or build in seen_keys:
        continue
    seen_keys.add(build)
    rel_date = f"{ymd[0:4]}-{ymd[4:6]}-{ymd[6:8]}"
    entries.append({
        "id": f"fuzzwork-{build}",
        "build": build,
        "label": f"Tranquility {rel_date}",
        "release_date": rel_date,
        "format": "csv",
        "base_url": f"{new_base}{folder}csv/",
        "approx_download_mb": 38.3,
    })

# Legacy 2019-11..2025-07 builds: href="sde-20250707-TRANQUILITY/"
# Pre-2019-11 dumps lack full modifierInfo (legacy dgmExpressions era), so filter >= 20191101.
for folder, ymd, suffix in sorted(
    set(re.findall(r'href="(sde-(\d{8})-TRANQUILITY(-\d+)?/)"', old_html)),
    key=lambda x: (x[1], x[2]),
    reverse=True,
):
    if int(ymd) < 20191101:
        continue
    # Deterministic non-colliding build key for date-keyed Fuzzwork archives
    extra = int(suffix[1:]) if suffix else 0
    build_key = int(ymd) * 10 + extra if extra else int(ymd)
    if build_key in seen_keys:
        continue
    seen_keys.add(build_key)
    rel_date = f"{ymd[0:4]}-{ymd[4:6]}-{ymd[6:8]}"
    label_suffix = f" #{extra}" if extra else ""
    entries.append({
        "id": f"fuzzwork-{ymd}{f'-{extra}' if extra else ''}",
        "build": build_key,
        "label": f"Tranquility {rel_date}{label_suffix}",
        "release_date": rel_date,
        "format": "csv_bz2",
        "base_url": f"{old_base}{folder}",
        "approx_download_mb": 3.7,
    })

entries.sort(key=lambda e: (e["release_date"], e["build"]), reverse=True)
catalog = {
    "generated_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "entries": entries,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(catalog, f, indent=2)
print(f"Wrote sde-catalog.json with {len(entries)} historical Fuzzwork entries (2019-11 -> present)")
PYEOF
rm -f "$TMP_NEW_HTML" "$TMP_OLD_HTML"

# 3. Pick the top MAX_BUILDS recent Tranquility builds to pre-compile as .bin.zst
CANDIDATES="$LATEST_BUILD"
if [[ -n "$FUZZ_NEW_HTML" ]]; then
  FUZZ_BUILDS="$(printf '%s' "$FUZZ_NEW_HTML" | grep -oE 'href="[0-9]+_[0-9]{8}_[0-9]+/"' | sed -E 's/href="([0-9]+)_.*/\1/' || true)"
  if [[ -n "$FUZZ_BUILDS" ]]; then
    CANDIDATES="$(printf '%s\n%s\n' "$CANDIDATES" "$FUZZ_BUILDS")"
  fi
fi

if [[ -f "${OUT_DIR}/sde-manifest.json" ]]; then
  EXISTING_BUILDS="$(jq -r '.builds[] | select(.build >= 3000000 and .build < 20000000) | .build' "${OUT_DIR}/sde-manifest.json" 2>/dev/null || true)"
  if [[ -n "$EXISTING_BUILDS" ]]; then
    CANDIDATES="$(printf '%s\n%s\n' "$CANDIDATES" "$EXISTING_BUILDS")"
  fi
fi

mapfile -t TARGET_BUILDS < <(
  printf '%s\n' "$CANDIDATES" \
    | grep -E '^[0-9]+$' \
    | awk '$1 >= 3000000 && $1 < 20000000' \
    | sort -rn -u \
    | head -n "$MAX_BUILDS"
)

echo "Target pre-compiled SDE builds (top ${MAX_BUILDS}): ${TARGET_BUILDS[*]}"

# Determine which target builds still need to be downloaded & compiled
MISSING_BUILDS=()
for b in "${TARGET_BUILDS[@]}"; do
  bundle="${OUT_DIR}/sde-${b}.bin.zst"
  if [[ -f "$bundle" ]] && [[ -f "${OUT_DIR}/sde-manifest.json" ]] && jq -e --argjson b "$b" '.builds | any(.build == $b)' "${OUT_DIR}/sde-manifest.json" >/dev/null 2>&1; then
    echo "  Build ${b} already present; skipping."
  else
    MISSING_BUILDS+=("$b")
  fi
done

# 4. Compile any missing builds using eve-sde-compiler (built once in --release)
if [[ "${#MISSING_BUILDS[@]}" -gt 0 ]]; then
  echo "Building eve-sde-compiler (release)..."
  cargo build --release -p eve-sde-compiler
  COMPILER_BIN="./target/release/eve-sde-compiler"

  TMP_ZIP="$(mktemp /tmp/eve-sde-XXXXXX.zip)"
  trap 'rm -f "$TMP_ZIP"' EXIT

  for b in "${MISSING_BUILDS[@]}"; do
    zip_url="${CCP_BUILD_ZIP_BASE}/eve-online-static-data-${b}-jsonl.zip"
    echo "Downloading CCP Tranquility JSONL SDE build ${b}..."
    if ! curl -fsSL --retry 3 "$zip_url" -o "$TMP_ZIP"; then
      if [[ "$b" == "$LATEST_BUILD" ]]; then
        echo "  Falling back to latest-jsonl.zip for build ${b}..."
        curl -fsSL --retry 3 "$CCP_LATEST_ZIP_URL" -o "$TMP_ZIP"
      else
        echo "  Warning: failed to download build ${b} from ${zip_url}; skipping."
        continue
      fi
    fi

    echo "Compiling stripped .bin.zst bundle for build ${b}..."
    "$COMPILER_BIN" compile-jsonl \
      --zip "$TMP_ZIP" \
      --out-dir "$OUT_DIR"
    rm -f "$TMP_ZIP"
  done
fi

# 5. Prune sde-manifest.json and OUT_DIR to retain at most MAX_BUILDS newest builds
if [[ -f "${OUT_DIR}/sde-manifest.json" ]]; then
  TMP_MF="$(mktemp)"
  jq --argjson max "$MAX_BUILDS" \
    '.builds |= (map(select(.build >= 3000000 and .build < 20000000)) | sort_by(-.build) | .[0:$max]) | .latest_build = (.builds[0].build // 0)' \
    "${OUT_DIR}/sde-manifest.json" > "$TMP_MF"
  mv "$TMP_MF" "${OUT_DIR}/sde-manifest.json"

  KEEP_FILES="$(jq -r '.builds[].filename' "${OUT_DIR}/sde-manifest.json")"
  for f in "${OUT_DIR}"/sde-*.bin.zst; do
    [[ -e "$f" ]] || continue
    base="$(basename "$f")"
    if ! printf '%s\n' "$KEEP_FILES" | grep -Fxq "$base"; then
      echo "Pruning expired SDE bundle: ${base}"
      rm -f "$f"
    fi
  done
fi

echo "Done! Retained $(jq '.builds | length' "${OUT_DIR}/sde-manifest.json") pre-compiled SDE builds in ${OUT_DIR}:"
ls -lh "$OUT_DIR"
