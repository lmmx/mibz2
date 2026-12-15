#!/usr/bin/env bash
# Cooperative i9-10900K external child for `bench-cross-stage-spell-direct-i9`.
#
# Four exact 2x2 factorial arms over complete contiguous `decode_parallel` output:
#   stock        -> stock-ab  (mibz2-whole: shipped 0.5.30 decode_parallel)
#   direct       -> stock-ab  (direct: #3528 corrected production placement semantics)
#   spell        -> spell-ab  (mibz2-whole: #3492 safe B3_movups spelling alone)
#   spell-direct -> spell-ab  (direct: #3492 safe B3_movups + #3528 direct placement)
#
# Builds ONLY two isolated release `ab` binaries (`stock-ab`, `spell-ab`) sharing one
# Cargo `--target-dir` (compiling dev-dependencies once), cached per exact
# (HEAD, rustc -vV, RUSTFLAGS, CARGO_ENCODED_RUSTFLAGS), with SHA-256 manifest verification.
# Both `validate --arms <arm>` and `child <arm> ...` exec the compiled binary itself.
set -euo pipefail

mode="${1:-}"
case "$mode" in
    validate)
        [[ $# == 3 && $2 == --arms ]] || exit 2
        arm=$3
        ;;
    child)
        [[ $# -ge 4 ]] || exit 2
        arm=$2
        shift 2
        ;;
    *)
        exit 2
        ;;
esac

case "$arm" in
    stock)        bin=stock-ab; ab_arm=mibz2-whole ;;
    direct)       bin=stock-ab; ab_arm=direct ;;
    spell)        bin=spell-ab; ab_arm=mibz2-whole ;;
    spell-direct) bin=spell-ab; ab_arm=direct ;;
    *) echo "unknown arm: $arm" >&2; exit 2 ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/cross-stage-spell-direct-${stamp%% *}"

if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/cross-stage-spell-direct.XXXXXXXX")"
    trap 'rm -rf "$work"' EXIT
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        shared_target="$work/build"
        for variant in stock spell; do
            python3 -B "$here/transfer.py" "$variant" "$work/source-$variant"
            (
                cd "$work/source-$variant"
                cargo build --quiet --release --locked --features pooled-division \
                    --example ab --target-dir "$shared_target"
            )
            cp "$shared_target/release/examples/ab" "$work/${variant}-ab"
        done
        rm -rf "$shared_target" "$work/source-stock" "$work/source-spell"
        cd "$work"
        sha256sum stock-ab spell-ab > manifest
        echo "cross-stage-spell-direct: $pin $(tr '\n' ' ' < manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
    trap - EXIT
fi

(cd "$cache" && sha256sum --check --quiet manifest)

if [[ "$mode" == validate ]]; then
    exec "$cache/$bin" validate --arms "$ab_arm"
fi

# Before any timed samples on the workstation, verify exact x4 bytes and width=10
# independently on both compiled binaries outside the measurement clock.
if [[ ! -f "$cache/x4-ok" ]]; then
    (
        cd "$root"
        "$cache/stock-ab" check-x4
        "$cache/spell-ab" check-x4
    ) >&2
    touch "$cache/x4-ok"
fi

exec "$cache/$bin" child "$ab_arm" "$@"
