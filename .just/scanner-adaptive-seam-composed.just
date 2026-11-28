# Frozen C6 physical i9-10900K full-guard adoption recipe for
# `scanner-adaptive-seam-composed` (adaptive 16-block-peak lookahead + one-shot seam
# window composed with bounded-slab forward lanes).
# Writes one self-contained run directory under
# target/scanner-adaptive-seam-composed/run-<UTC> and packs it via bench/bundle.sh
# (`just submit bench-scanner-adaptive-seam-composed`).
bench-scanner-adaptive-seam-composed *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/scanner-adaptive-seam-composed"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"

    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!

    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then
        echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"
      fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT

    python3 bench/scanner_adaptive_seam_composed.py run "$out" {{args}}
