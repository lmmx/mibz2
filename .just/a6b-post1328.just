# Frozen C6 physical i9-10900K verification recipe for post-#1328 A6b fast dict & zero-BC setup
# (`a6b-post1328-fast-build`). Writes one self-contained run directory under
# target/a6b-post1328/run-<UTC> and packs it via bench/bundle.sh (`just submit bench-a6b-post1328`).
bench-a6b-post1328 *args:
    #!/usr/bin/env bash
    set -euo pipefail

    export RUSTUP_TOOLCHAIN=1.99.1

    parent="$PWD/target/a6b-post1328"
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

    python3 bench/a6b_post1328_i9.py run "$out" {{args}}
