# Frozen i9 run of the backward-search prototype (claim backward-search; branch
# prototype/backward-search; research/explorations/backward-search/DESIGN.md's kill rule):
# the search's routes against decode_parallel + memmem and the shipped in-memory parallel reader,
# Wikidata x4 and text x4, 10 and 4 workers, default and 32-byte-aligned builds.
#   just submit bench-backward-search-i9
bench-backward-search-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/backward-search-i9"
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
    python3 research/explorations/backward-search/i9.py "$out"
