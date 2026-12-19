#!/usr/bin/env bash
# ARM@child.sh for bench-general-dispatch-x4-i9 (README.md, the frozen registration).
#
# Every arm reads the same single prepared file: the four pinned members of
# wikidata-x4.concat joined once, at `validate`, into a cache file outside any timed region,
# its digest recorded in a manifest and checked before every run. No arm joins anything while
# it is timed (bench-general-dispatch-i9's harness fault: there the pin's ab joined the
# members inside its timed region while master's read one prepared file).
#
# Arms (each `mibz2-whole`, the shipped dispatch, no `with_general_from` override):
#   cand-default / cand-jcc32      the pin's tree (its src equals CAND's, README)
#   master-default / master-jcc32  master at BASE, the candidate's first parent's base
# All four built the same way: `git archive` of the commit, `cargo build --release --locked
# --example ab`, RUSTFLAGS unset (default) or exactly JCC (jcc32), into a cache keyed by the
# pin, BASE, the build and the compiler. Each run on every CPU of the first N cores
# (`ab cores-list N`, the pin's ab): 4 and 8 threads on 4 cores, 6 and 12 on 6, 16 on 8,
# 10 and 20 on all 10.
set -euo pipefail
BASE=d9b58c32f7b83c00d20814b2463ab7287ab866e0
JCC="-C llvm-args=-x86-branches-within-32B-boundaries"
MEMBER_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; name=$3 ;;
    child) [[ $# == 4 ]] || exit 2; name=$2; t=$3; file=$4 ;;
    *) exit 2 ;;
esac
case $name in
    cand-default) who=pin; build=default ;;
    cand-jcc32) who=pin; build=jcc32 ;;
    master-default) who=base; build=default ;;
    master-jcc32) who=base; build=jcc32 ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
ab="$root/target/release/examples/ab"
[[ -x $ab ]] || exit 2
if [[ $1 == validate && ${GENERAL_DISPATCH_X4_DRY:-} == 1 ]]; then
    # (validate.py's CI dry run only: the arm accepted by the pin's ab, nothing built or
    # joined; the workstation never sets this, and a run never reads it)
    exec "$ab" validate --arms mibz2-whole
fi
[[ $who == pin ]] && commit=$pin || commit=$BASE
flags=""
[[ $build == jcc32 ]] && flags=$JCC
stamp="$(printf '%s\n' "$pin" "$BASE" "$commit" "$build" "$(cd "$root" && rustc -vV)" | sha256sum)"
cache="$root/target/general-dispatch-x4-${stamp%% *}"
if [[ ! -d $cache ]]; then
    [[ $1 == validate ]] || exit 2 # (built at validate only: never inside a run)
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/general-dispatch-x4.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
        mkdir "$work/src"
        git -C "$root" archive "$commit" | tar -x -C "$work/src"
        cd "$work/src"
        if [[ -n $flags ]]; then export RUSTFLAGS=$flags; fi
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/ab"
        rm -rf "$work/build" "$work/src"
        cd "$work"
        sha256sum ab > manifest
        echo "general-dispatch-x4 $name $commit build $build pin $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache" 2>/dev/null || rm -rf "$work" # (a concurrent build won)
fi
(cd "$cache" && sha256sum --check --quiet manifest)
exe="$cache/ab"
# the single prepared input, shared by every arm
concat="$here/wikidata-x4.concat"
flatdir="$root/target/general-dispatch-x4-input"
flat="$flatdir/wikidata-x4.bz2"
if [[ ! -f $flatdir/manifest ]]; then
    [[ $1 == validate ]] || exit 2 # (joined at validate only: never inside a run)
    mkdir -p "$flatdir"
    : > "$flat.part"
    size=0
    while IFS= read -r m; do
        [[ -n $m ]] || continue
        [[ "$(sha256sum < "$root/$m")" == "$MEMBER_SHA  -" ]] || { echo "member $m not $MEMBER_SHA" >&2; exit 2; }
        cat "$root/$m" >> "$flat.part"
        size=$((size + $(stat -c %s "$root/$m")))
    done < "$concat"
    [[ $(stat -c %s "$flat.part") == "$size" ]] || exit 2
    mv "$flat.part" "$flat"
    (cd "$flatdir" && sha256sum wikidata-x4.bz2 > manifest.part && mv manifest.part manifest)
    echo "general-dispatch-x4 input $(cat "$flatdir/manifest")" >&2
fi
if [[ $1 == validate ]]; then
    (cd "$flatdir" && sha256sum --check --quiet manifest)
    exec "$exe" validate --arms mibz2-whole
fi
[[ $file == */wikidata-x4.concat ]] || exit 2
case $t in
    4 | 8) n=4 ;;
    6 | 12) n=6 ;;
    16) n=8 ;;
    10 | 20) n=10 ;;
    *) exit 2 ;;
esac
mask="$("$ab" cores-list "$n")"
exec taskset -c "$mask" "$exe" child mibz2-whole "$t" "$flat"
