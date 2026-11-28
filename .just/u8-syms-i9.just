# Frozen C6 physical i9-10900K adoption recipe for `u8-syms-handover-build`
# (`SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` vs master control `60db3337`).
# Writes one self-contained run directory under target/u8-syms-i9/run-<UTC>
# and packs it into one tarball via bench/bundle.sh (`just submit bench-u8-syms-i9`).
bench-u8-syms-i9 *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/u8-syms-i9"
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

    python3 bench/u8_syms_i9.py run "$out" {{args}}
