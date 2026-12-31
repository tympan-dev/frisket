#!/usr/bin/env bash
# End-to-end proof gate for Frisket (tauten 2.10 / v2.10.0):
# 1. Charon + Aeneas extraction of crates/frisket-kernel with -abort-on-error
#    and zero-drift check against proofs/Extracted/.
# 2. `lake build TautenMachine.Calibrate Extracted Proofs Audit` (full axiom
#    audit: only propext, Classical.choice, Quot.sound).
# 3. Single-session in-Lean kernel calibration (`proofs/Calibrate.lean`),
#    emitting `CALIBRATE_SUMMARY ... failures=0` checked by `cargo-tauten proofs`.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
MODE="${1:-gate}"
STARTED="$(date +%s)"
stamp() { echo "[$(( $(date +%s) - STARTED ))s] $*"; }

TMP_DIR="$(mktemp -d /tmp/frisket-proof-gate.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

stamp "extract: charon $(charon version) / aeneas $(aeneas -version)"
EXTRACT_OUT="$TMP_DIR/kernel-extract"
sh "$ROOT/proofs/extract.sh" "$ROOT/crates/frisket-kernel" "$EXTRACT_OUT" -- -abort-on-error

if [[ "$MODE" == "--extract-only" ]]; then
  if grep -Eq '^[[:space:]]*axiom[[:space:]]' "$EXTRACT_OUT"/*.lean; then
    echo "FAIL: extracted Lean contains opaque axioms" >&2
    exit 1
  fi
  stamp "extract-only: OK (0 axioms)"
  exit 0
fi

stamp "drift check against proofs/Extracted"
if ! diff -ru "$ROOT/proofs/Extracted" "$EXTRACT_OUT"; then
  echo "FAIL: proofs/Extracted differs from fresh translation of crates/frisket-kernel; run 'scripts/proofs refresh'" >&2
  exit 1
fi

LAKE_CACHE="${TAUTEN_LAKE_CACHE:-${FRISKET_LAKE_CACHE:-$TMP_DIR/lake-cache}}"
mkdir -p "$LAKE_CACHE/packages" "$LAKE_CACHE/build"
if [[ -d /work/proofs/.lake/packages ]]; then
  for pkg in /work/proofs/.lake/packages/*; do
    base="$(basename "$pkg")"
    if [[ ! -e "$LAKE_CACHE/packages/$base" ]]; then
      ln -s "$pkg" "$LAKE_CACHE/packages/$base"
    fi
  done
fi

PROOFS_WORK="$TMP_DIR/proofs"
cp -a "$ROOT/proofs" "$PROOFS_WORK"
rm -rf "$PROOFS_WORK/.lake"
ln -s "$LAKE_CACHE" "$PROOFS_WORK/.lake"

stamp "lake build (TautenMachine.Calibrate, Extracted, Proofs, Audit)"
(
  cd "$PROOFS_WORK"
  lake build TautenMachine.Calibrate Extracted Proofs Audit
)

stamp "in-Lean calibration (Calibrate.lean)"
(
  cd "$PROOFS_WORK"
  lake env lean Calibrate.lean
)

stamp "proofs gate: OK"
