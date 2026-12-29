#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=$PWD/research/composition-probes/fenced-prefix-links/whole
rev=c62ca639ea2f04778674b1b8b3c06f4d1f67ef05
mkdir -p target
w=$(mktemp -d "$PWD/target/fence-call.XXXXXX")
echo "$w"
flags=(-C target-cpu=skylake --check-cfg 'cfg(observe)')
case "$1" in
    audit|trace) flags+=(--cfg observe) ;;
    default) ;;
    jcc32) flags+=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp) ;;
    *) exit 1 ;;
esac
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
rustc +1.99.1 --version --verbose > "$w/toolchain"
echo "${flags[*]}" >> "$w/toolchain"
for arm in stock trial; do
    t=$(mktemp -d "$PWD/target/fence-src.XXXXXX")
    echo "$t" > "$w/$arm-dir"
    git archive "$rev" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
    touch "$t/probe-export"
    if [[ "$arm" == trial ]]; then python3 -B "$d/export.py" "$t"; fi
    if [[ "$arm" == trial && "$1" == trace ]]; then python3 -B "$d/probe.py" install "$t"; fi
    cat >> "$t/src/lib.rs" <<'EOF'

/// Only exposed in the matched exports. Bypass the hardware threshold,
/// keeping the attempted output, all input guards and normal fallback.
pub fn priced_call(b:&[u8], threads:usize)->(Result<Vec<u8>,Error>,usize) {
    if let Some((v,k))=placed::contiguous::budget::attempt_budget(b,threads,placed::contiguous::MAX_OUTPUT){
        (Ok(v),k)
    }else{
        (decode_parallel(b,threads),0)
    }
}
EOF
    export CARGO_TARGET_DIR="$w/build-$arm"
    (cd "$t"; cargo +1.99.1 rustc --locked --release --lib -- -C "metadata=fences$arm" "${flags[@]}")
    cp "$CARGO_TARGET_DIR/release/libmibz2.rlib" "$w/lib$arm.rlib"
done
rustc +1.99.1 -O -C target-cpu=skylake --edition=2021 "$d/driver.rs" \
    --extern "stock=$w/libstock.rlib" --extern "trial=$w/libtrial.rlib" -o "$w/calls"
objdump -Cd "$w/calls" > "$w/calls.s"
echo "Binaries and disassembly at $w" >&2
