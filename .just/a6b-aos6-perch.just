# Frozen C6 physical i9-10900K adoption recipe for the ported A6b endpoint
# (`a6b-overlay-dict-route-scoped-rescue`; registration
# docs/journal/2026-12-06-a6b-aos6-perch-port/registration.md). Writes one self-contained run
# directory under target/a6b-aos6-perch/run-<UTC> and packs it via bench/bundle.sh
# (`just submit bench-a6b-aos6-perch`).
bench-a6b-aos6-perch *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/a6b-aos6-perch"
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

    python3 bench/a6b_aos6_perch_i9.py run "$out" {{args}}
