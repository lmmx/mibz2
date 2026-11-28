# Frozen C6 physical i9-10900K adoption recipe for the default OpenCells A5 + A6a redesign
# (`default-a5a6a-fast-build`: guarded 1008/1024 OutQ16, packed Slot8 + lazy thin[a], injective pass).
# Writes one self-contained run directory under target/default-a5a6a-i9/run-<UTC>
# and packs it into one tarball via bench/bundle.sh (`just submit bench-default-a5a6a-i9`).
bench-default-a5a6a-i9 *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/default-a5a6a-i9"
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

    python3 bench/default_a5a6a_i9.py run "$out" {{args}}
