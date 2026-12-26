#!/usr/bin/env bash
# Build and dispatch isolated stock, H81, and b2v9 ab child binaries in default (D)
# and JCC-aligned (J, *32) code layouts from pinned BASE 935239c7f9eabd1a01b87fd8a29988d78bde0fb6.
# examples/ab.rs hashes every decoded output and checks equality across all arms.
set -euo pipefail

BASE="935239c7f9eabd1a01b87fd8a29988d78bde0fb6"
JCC="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"

case ${1:-} in
    validate)
        [[ $# == 3 && $2 == --arms ]] || exit 2
        arm=$3
        ;;
    child)
        [[ $# -ge 4 ]] || exit 2
        arm=$2
        ;;
    *)
        exit 2
        ;;
esac

case $arm in
    stock|stock32|h81|h8132|b2v9|b2v932) ;;
    *) exit 2 ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$BASE" "$(cd "$root" && rustc -vV)" \
    "${RUSTFLAGS:-}" "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/cheap-strip-constructor-${stamp%% *}"

build_one() {
    local work="$1" label="$2" mode="$3" layout="$4"
    local src="$work/src-$label"
    local tgt="$work/build-$label"
    mkdir -p "$src"
    git -C "$root" archive "$BASE" | tar -x -C "$src"
    case $mode in
        stock) ;;
        h81)
            git -C "$src" apply "$here/b2v9-vs-base.patch"
            git -C "$src" apply -R "$here/b2v9-vs-h81.patch"
            ;;
        b2v9)
            git -C "$src" apply "$here/b2v9-vs-base.patch"
            ;;
    esac
    if [[ "$layout" == "J" ]]; then
        RUSTFLAGS="$JCC" cargo build --quiet --release --locked --example ab \
            --manifest-path "$src/Cargo.toml" --target-dir "$tgt"
    else
        cargo build --quiet --release --locked --example ab \
            --manifest-path "$src/Cargo.toml" --target-dir "$tgt"
    fi
    cp "$tgt/release/examples/ab" "$work/$label-child"
    rm -rf "$tgt" "$src"
}

if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/cheap-strip-constructor.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
        build_one "$work" stock stock D
        build_one "$work" stock32 stock J
        build_one "$work" h81 h81 D
        build_one "$work" h8132 h81 J
        build_one "$work" b2v9 b2v9 D
        build_one "$work" b2v932 b2v9 J
        cd "$work"
        sha256sum stock-child stock32-child h81-child h8132-child b2v9-child b2v932-child > manifest
        echo "cheap-strip-constructor $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi

(cd "$cache" && sha256sum --check --quiet manifest)

case $1 in
    validate)
        exec "$cache/$arm-child" validate --arms mibz2
        ;;
    child)
        exec "$cache/$arm-child" child mibz2 "${@:3}"
        ;;
esac
