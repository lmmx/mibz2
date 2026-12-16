#!/usr/bin/env bash
# Isolated external binaries (`stock-child`, `fused-child`, `qbase-child`, `qearly-child`)
# staged purely from committed HEAD and built with one shared Cargo target-dir.
# Both `validate --arms <arm>` and `child <arm> ...` execute the compiled child binaries.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# -ge 4 && $3 == 10 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in
    stock|fused|qbase|qearly) name=$arm ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/deferred-tour-i9-${stamp%% *}"
if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/deferred-tour-i9.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        base_flags="${RUSTFLAGS:-}"
        for a in stock fused qbase qearly; do
            python3 -B "$here/stage.py" "$work/$a" "$a"
        done
        # Build stock (unmodified 0.5.31) with exact base flags
        cd "$work/stock"
        RUSTFLAGS="$base_flags" cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/stock-child"
        cargo clean --quiet --release -p mibz2 --target-dir "$work/build"
        # Build fused (#3491 direct-spell-fused-clmul-settlement reference control)
        cd "$work/fused"
        RUSTFLAGS="$base_flags" cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/fused-child"
        cargo clean --quiet --release -p mibz2 --target-dir "$work/build"
        # Build qbase (unchanged #3481 Q control) with --cfg arm_ew_full
        cd "$work/qbase"
        RUSTFLAGS="$base_flags --cfg arm_ew_full" cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/qbase-child"
        cargo clean --quiet --release -p mibz2 --target-dir "$work/build"
        # Build qearly (#3481 follow-up Q3) with --cfg arm_ew_full --cfg q3_early
        cd "$work/qearly"
        RUSTFLAGS="$base_flags --cfg arm_ew_full --cfg q3_early" cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/qearly-child"
        rm -rf "$work/build" "$work/stock" "$work/fused" "$work/qbase" "$work/qearly"
        cd "$work"
        s_sha="$(sha256sum stock-child | awk '{print $1}')"
        f_sha="$(sha256sum fused-child | awk '{print $1}')"
        b_sha="$(sha256sum qbase-child | awk '{print $1}')"
        e_sha="$(sha256sum qearly-child | awk '{print $1}')"
        [[ "$s_sha" != "$f_sha" && "$s_sha" != "$b_sha" && "$s_sha" != "$e_sha" \
            && "$f_sha" != "$b_sha" && "$f_sha" != "$e_sha" && "$b_sha" != "$e_sha" ]] || exit 2
        sha256sum stock-child fused-child qbase-child qearly-child >manifest
        echo "deferred-tour-i9 $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
if [[ "$1" == child && ! -f "$cache/x4-ok" ]]; then
    (
        cd "$root"
        echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum --check --quiet
        "$cache/stock-child" check-deferred-tour-x4
        "$cache/fused-child" check-deferred-tour-x4
        "$cache/qbase-child" check-deferred-tour-x4
        "$cache/qearly-child" check-deferred-tour-x4
    ) >&2
    touch "$cache/x4-ok"
fi
exec "$cache/$name-child" "$@"
