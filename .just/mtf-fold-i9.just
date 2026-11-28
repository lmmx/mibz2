# Frozen C6 physical i9-10900K full-guard adoption recipe for the composed
# `mtf-fold` (`d321fef8`) + `F8` (`4fe4f865`) + `bitmap_prescan_bmi2` stack.
# Writes one self-contained run directory under target/mtf-fold-i9/run-<UTC>
# and packs it into one tarball via bench/bundle.sh (`just submit bench-mtf-fold-i9`).
bench-mtf-fold-i9 *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/mtf-fold-i9"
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

    python3 bench/mtf_fold_i9.py run "$out" {{args}}
