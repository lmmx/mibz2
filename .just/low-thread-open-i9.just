# Frozen C6 physical i9-10900K adoption recipe for `low-thread-open-unification`
# (`t = 1..3` unified `OpenCells` with bounded 80 KiB four-lane emission vs shipped `Cells`).
# Writes one self-contained run directory under target/low-thread-open-i9/run-<UTC>
# and packs it into one tarball via bench/bundle.sh (`just submit bench-low-thread-open-i9`).
bench-low-thread-open-i9 *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/low-thread-open-i9"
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
      exec 1>&3 4>&2
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT

    python3 bench/low_thread_open_i9.py run "$out" {{args}}
