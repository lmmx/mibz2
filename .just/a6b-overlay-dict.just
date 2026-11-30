# Frozen C6 physical i9-10900K verification recipe for the combined A6b overlay-dict rescue
# (`a6b-overlay-dict-rescue`). Writes one self-contained run directory under
# target/a6b-overlay-dict/run-<UTC> and packs it via bench/bundle.sh (`just submit bench-a6b-overlay-dict`).
bench-a6b-overlay-dict *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/a6b-overlay-dict"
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

    python3 bench/a6b_overlay_dict_i9.py run "$out" {{args}}
