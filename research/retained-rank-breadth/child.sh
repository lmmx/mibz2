#!/usr/bin/env bash
# ab run calls validate once per registered arm and child once per cell.
set -euo pipefail
BASE=7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b
RANK=792b492424e7a0fdddfa8a9537839fb631deefc4
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
cd "$root"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child)
        [[ $# == 4 ]] || exit 2
        case $3 in
            1|6|8|10) ;;
            *) echo "unexpected threads $3" >&2; exit 2 ;;
        esac
        arm=$2
        ;;
    *) echo 'expected validate --arms ARM or child ARM THREADS FILE' >&2; exit 2 ;;
esac
features=par-fused,worker-kernel-stack,split-flatq
case $arm in
    base|base32) pin=$BASE ;;
    rank|rank32) pin=$RANK; features+=,retained-ranks ;;
    *) echo "unknown retained-rank-breadth arm $arm" >&2; exit 2 ;;
esac
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_ENCODED_RUSTFLAGS
export RUSTFLAGS=
if [[ $arm == *32 ]]; then
    export RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries"
fi

# Each pin and alignment gets its own release executable under target/.
key=$(sha256sum "$here/clock.rs" "$here/child.sh" | sha256sum | cut -c1-64)
work=$root/target/retained-rank-breadth/$key/$arm
exe=$work/build/release/retained_breadth_clock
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
        cp "$here/clock.rs" "$tree/src/bin/retained_breadth_clock.rs"
        (
            cd "$tree"
            cargo build --release --locked --target-dir "$work/build" \
                --features "$features" --bin retained_breadth_clock >&2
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
