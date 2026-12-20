#!/usr/bin/env bash
# ab run calls validate once per registered arm and child once per cell.
set -euo pipefail
BASE=6efb039ecb2ed8d5ecc57b51a078aac3f16a36de
WIDTH=31914c851b187893b5a5c183fd20013fd87c66d1
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
cd "$root"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 && $3 == 10 ]] || exit 2; arm=$2 ;;
    *) echo 'expected validate --arms ARM or child ARM 10 FILE' >&2; exit 2 ;;
esac
features=par-fused,worker-kernel-stack,split-flatq
case $arm in
    base|base32) pin=$BASE ;;
    width|width32) pin=$WIDTH; features+=,width-queue ;;
    *) echo "unknown width-queue arm $arm" >&2; exit 2 ;;
esac
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_ENCODED_RUSTFLAGS
export RUSTFLAGS=
if [[ $arm == *32 ]]; then
    export RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries"
fi

# Each pin and alignment gets its own release executable. Leave the source
# checkout unchanged. This directory is an ordinary rebuildable Cargo cache.
key=$(sha256sum "$here/../retained-rank-transfer/clock.rs" "$here/child.sh" | sha256sum | cut -c1-64)
work=$root/target/width-queue-transfer/$key/$arm
exe=$work/build/release/width_clock
if [[ $1 == validate || ! -x $exe || ! -s $work/built ]]; then
    compiler=$(rustc -vV)
    [[ $compiler == 'rustc 1.99.1 (58cf8f9c3 2026-10-13)'$'\n'* ]] || {
        echo "unexpected rustc: $compiler" >&2
        exit 2
    }
    want="$pin|$RUSTFLAGS|$features|$compiler"
    if [[ ! -x $exe || ! -s $work/built || $(< "$work/built") != "$want" ]]; then
        if ! git cat-file -e "$pin^{commit}" 2>/dev/null; then
            git fetch --quiet --no-tags --depth=1 origin "$pin" >&2
        fi
        mkdir -p "$work"
        tree=$(mktemp -d "$work/src.XXXXXX")
        trap 'rm -rf -- "$tree"' EXIT
        git archive "$pin" Cargo.lock Cargo.toml README.md rust-toolchain.toml \
            src benches tests examples | tar -x -C "$tree"
        mkdir -p "$tree/src/bin"
        cp "$here/../retained-rank-transfer/clock.rs" "$tree/src/bin/width_clock.rs"
        (
            cd "$tree"
            cargo build --release --locked --target-dir "$work/build" \
                --features "$features" --bin width_clock >&2
        )
        test -x "$exe"
        printf '%s\n' "$want" > "$work/built"
        sha256sum "$exe" > "$work/digest"
        rm -rf -- "$tree"
        trap - EXIT
    fi
    sha256sum -c --status "$work/digest"
fi
if [[ $1 == validate ]]; then
    echo 'ab validate/1 parallel'
    exit 0
fi
exec "$exe" "$3" "$4" "$(getconf CLK_TCK)"
