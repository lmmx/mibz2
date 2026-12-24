#!/usr/bin/env bash
# Verify raw, edited and densely relabelled tapes before any clock.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/composition-probes/suffix-quota-links
rev=552d93e693ba3af6d21c331f1ba16c41e2e50ef6
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c - >&2
mkdir -p target
t=$(mktemp -d "$PWD/target/quota-spell.XXXXXX")
echo "$t"
git archive "$rev" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
touch "$t/probe-export"
export CARGO_TARGET_DIR="$t/build" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
python3 -B "$d/lift.py" "$t"
rustc +1.99.1 --version --verbose
for mode in default jcc32; do
    flags=(-C target-cpu=skylake --check-cfg 'cfg(frozen)' --check-cfg 'cfg(paid)')
    if [[ "$mode" == jcc32 ]]; then
        flags+=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp)
    fi
    (cd "$t"; cargo +1.99.1 rustc --locked --release --lib -- "${flags[@]}")
    rustc +1.99.1 -O -C target-cpu=skylake --edition=2021 "$t/examples/probe.rs" --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" -L "dependency=$CARGO_TARGET_DIR/release/deps" -o "$t/$mode"
    objdump -Cd "$t/$mode" > "$t/$mode.s"
    QUOTA_CHECK=1 taskset -c 2 "$t/$mode" corpora/wikidata.bz2 > "$t/$mode.check"
    test "$(wc -l < "$t/$mode.check")" -eq 233
done
cmp "$t/default.check" "$t/jcc32.check"
for mode in default jcc32; do
    test "$(grep -c '^[0-9a-f]* <.*::solve::emit>:' "$t/$mode.s")" -eq 1
    grep -E '^[0-9a-f]* <.*(solve::emit\>|spell_inline_long_avx2\>|spell_program_page\>)>:' "$t/$mode.s"
done
if [[ "${1:-}" == --measure ]]; then
    for mode in default jcc32; do
        taskset -c 2 "$t/$mode" corpora/wikidata.bz2 > "$t/$mode.tsv"
        test "$(wc -l < "$t/$mode.tsv")" -eq 233
    done
fi
