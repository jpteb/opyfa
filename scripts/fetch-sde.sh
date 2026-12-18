#!/usr/bin/env bash
set -euo pipefail

# Fetch and compile CCP's official Tranquility JSONL SDE into a compact (~380 KB)
# .bin.zst bundle + sde-manifest.json without committing SDE binaries to Git.
#
# Usage:
#   ./scripts/fetch-sde.sh [out_dir]
# Optional env:
#   EXISTING_SDE_BASE_URL - Live Pages /sde URL to preserve previous compiled Tranquility builds

OUT_DIR="${1:-web-ui/public/sde}"
CCP_META_URL="https://developers.eveonline.com/static-data/tranquility/latest.jsonl"
CCP_ZIP_URL="https://developers.eveonline.com/static-data/eve-online-static-data-latest-jsonl.zip"

mkdir -p "$OUT_DIR"

echo "Checking latest CCP Tranquility SDE build..."
LATEST_JSON="$(curl -fsSL --retry 3 "$CCP_META_URL")"
LATEST_BUILD="$(printf '%s\n' "$LATEST_JSON" | jq -r '.buildNumber')"
RELEASE_DATE="$(printf '%s\n' "$LATEST_JSON" | jq -r '.releaseDate')"
echo "Latest CCP Tranquility SDE: build ${LATEST_BUILD} (${RELEASE_DATE})"

# Optionally carry over previously compiled real Tranquility builds (>= 3000000)
# from the currently deployed GitHub Pages site so users can switch between historical patches.
if [[ -n "${EXISTING_SDE_BASE_URL:-}" ]]; then
  LIVE_MANIFEST="$(mktemp)"
  if curl -fsSL "${EXISTING_SDE_BASE_URL}/sde-manifest.json" -o "$LIVE_MANIFEST" 2>/dev/null; then
    echo "Found existing deployed sde-manifest.json; preserving real Tranquility builds..."
    KEPT_BUILDS="[]"
    while IFS= read -r entry; do
      b="$(printf '%s' "$entry" | jq -r '.build')"
      f="$(printf '%s' "$entry" | jq -r '.filename')"
      # Skip legacy synthetic sample builds (< 3000000)
      if (( b < 3000000 )); then
        continue
      fi
      if [[ -f "${OUT_DIR}/${f}" ]] || curl -fsSL --retry 2 "${EXISTING_SDE_BASE_URL}/${f}" -o "${OUT_DIR}/${f}" 2>/dev/null; then
        KEPT_BUILDS="$(printf '%s' "$KEPT_BUILDS" | jq --argjson e "$entry" '. + [$e]')"
        echo "  Preserved build ${b} (${f})"
      fi
    done < <(jq -c '.builds[]' "$LIVE_MANIFEST")

    if [[ "$(printf '%s' "$KEPT_BUILDS" | jq 'length')" -gt 0 ]]; then
      printf '%s' "$KEPT_BUILDS" | jq 'sort_by(-.build) | {latest_build: .[0].build, builds: .}' > "${OUT_DIR}/sde-manifest.json"
    fi
  fi
  rm -f "$LIVE_MANIFEST"
fi

TARGET_BUNDLE="${OUT_DIR}/sde-${LATEST_BUILD}.bin.zst"
if [[ -f "$TARGET_BUNDLE" ]] && [[ -f "${OUT_DIR}/sde-manifest.json" ]] && jq -e --argjson b "$LATEST_BUILD" '.builds | any(.build == $b)' "${OUT_DIR}/sde-manifest.json" >/dev/null 2>&1; then
  echo "SDE build ${LATEST_BUILD} is already present in ${OUT_DIR}; skipping download."
  exit 0
fi

TMP_ZIP="$(mktemp /tmp/eve-sde-XXXXXX.zip)"
trap 'rm -f "$TMP_ZIP"' EXIT

echo "Downloading CCP Tranquility JSONL SDE zip..."
curl -fsSL --retry 3 "$CCP_ZIP_URL" -o "$TMP_ZIP"

echo "Compiling stripped .bin.zst bundle with eve-sde-compiler..."
cargo run --release -p eve-sde-compiler -- compile-jsonl \
  --zip "$TMP_ZIP" \
  --out-dir "$OUT_DIR"

echo "Done! Contents of ${OUT_DIR}:"
ls -lh "$OUT_DIR"
