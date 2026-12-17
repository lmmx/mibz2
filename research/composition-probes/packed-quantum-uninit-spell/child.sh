#!/usr/bin/env bash
# One cold build building four separate zero-dispatch fat-LTO `ab` children from committed
# HEAD (`stock`, `u_only`, `u_o`, and `p_u_s_o`) over a shared Cargo target-dir.
# `stock` is unmodified post-#3577 master (`decode_parallel` direct placement + direct-page
# spelling + 8 KiB fused CLMUL/RLE1 settlement).
# Both `validate --arms <arm>` and `child <arm> 10 <file>` execute the compiled child binaries.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child|smoke) [[ $# -ge 4 && $3 == 10 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in
    stock|u_only|u_o|p_u_s_o) name=$arm ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/pq-uninit-spell-${stamp%% *}"
if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/pq-uninit-spell.XXXXXXXX")"
    trap 'rm -rf "$work"' EXIT
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        first=1
        for a in stock u_only u_o p_u_s_o; do
            mode=standalone
            stage_arm=$a
            if [[ $a == stock ]]; then
                mode=stock
            elif [[ $a == u_only ]]; then
                stage_arm=u
            fi
            python3 -B "$here/stage.py" "$work/$a" --mode "$mode" --arm "$stage_arm" --ab-arm "$a" --from-git-head
            (
                cd "$work/$a"
                if [[ $first == 0 ]]; then
                    cargo clean --quiet --release -p mibz2 --target-dir "$work/build"
                fi
                cargo build --quiet --release --locked --example ab --target-dir "$work/build"
            )
            cp "$work/build/release/examples/ab" "$work/$a-child"
            first=0
        done
        rm -rf "$work/build" "$work/stock" "$work/u_only" "$work/u_o" "$work/p_u_s_o"
        cd "$work"
        sha256sum stock-child u_only-child u_o-child p_u_s_o-child >manifest
        [[ $(awk '{print $1}' manifest | sort -u | wc -l) == 4 ]] || exit 2
        echo "pq-uninit-spell $pin $(tr '\n' ' ' < manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
    trap - EXIT
fi
(cd "$cache" && sha256sum --check --quiet manifest)
if [[ "$1" == validate ]]; then
    exec "$cache/$name-child" validate --arms "$name"
fi
if [[ "$1" == smoke ]]; then
    exec "$cache/$name-child" child "$name" "${@:3}"
fi
# Before any timed samples on the workstation, run the untimed x4 SHA-256 exactness gate
# once per cached build across all four compiled binaries.
if [[ ! -f "$cache/x4-ok" ]]; then
    (
        cd "$root"
        echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum --check --quiet
        "$cache/stock-child" check-pq-x4
        "$cache/u_only-child" check-pq-x4
        "$cache/u_o-child" check-pq-x4
        "$cache/p_u_s_o-child" check-pq-x4
    ) >&2
    touch "$cache/x4-ok"
fi
exec "$cache/$name-child" child "$name" "${@:3}"
