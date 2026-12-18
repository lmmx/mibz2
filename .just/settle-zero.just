# Frozen i9 comparison of settle 0 against settle 2 (docs/journal/2026-12-17-settle-zero-registration.md):
# one ab and a byte-identical copy, Wikidata and text, 1/4/8/10/20 threads, pinned and
# unpinned, settle 0/2/2/0 blocks. Its verdict alone may change bench/settle_policy.json.
#   just submit bench-settle-zero
bench-settle-zero:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/settle-zero"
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
    python3 bench/settle_zero.py run "$out"
