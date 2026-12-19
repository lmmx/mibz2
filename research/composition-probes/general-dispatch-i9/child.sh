#!/usr/bin/env bash
# ARM@child.sh for bench-general-dispatch-i9 (README.md, the frozen registration).
#
# ab run (the pin's, no placement flag) calls `child.sh validate --arms NAME` once and
# `child.sh child NAME T FILE` for each run. Each run is restricted here to every CPU of the
# affinity's first N cores (`ab cores-list N`), N the registered cores for T threads, so the
# affinity is whole cores as an unpinned process's is: 4 and 8 threads on 4 cores, 6 and 12
# on 6, 16 on 8, 10 and 20 on all 10.
#
# Arms: general-* and older-* are the pin's ab under `ARM+general` / `ARM+older`
# (with_general_from 1 / usize::MAX); master-* are master's own ab at the commit the
# candidate merges onto (d9b58c32, its first parent: the only difference is the general
# dispatch), built once into a cache keyed by both commits and the compiler. Every arm is
# given one materialised copy of a .concat corpus (master's ab predates .concat). -stream is the
# streaming reader (ab's `mibz2`), -whole the whole-output decode_parallel (`mibz2-whole`).
set -euo pipefail
BASE=d9b58c32f7b83c00d20814b2463ab7287ab866e0
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; name=$3 ;;
    child) [[ $# == 4 ]] || exit 2; name=$2; t=$3; file=$4 ;;
    *) exit 2 ;;
esac
case $name in
    general-stream) arm=mibz2+general; who=pin ;;
    older-stream) arm=mibz2+older; who=pin ;;
    general-whole) arm=mibz2-whole+general; who=pin ;;
    older-whole) arm=mibz2-whole+older; who=pin ;;
    master-stream) arm=mibz2; who=base ;;
    master-whole) arm=mibz2-whole; who=base ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
ab="$root/target/release/examples/ab"
[[ -x $ab ]] || exit 2
if [[ $who == base ]]; then
    stamp="$(printf '%s\n' "$pin" "$BASE" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
        "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
    cache="$root/target/general-dispatch-${stamp%% *}"
    if [[ ! -d $cache ]]; then
        mkdir -p "$root/target"
        work="$(mktemp -d "$root/target/general-dispatch.XXXXXXXX")"
        (
            unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
            mkdir "$work/src"
            git -C "$root" archive "$BASE" | tar -x -C "$work/src"
            cd "$work/src"
            cargo build --quiet --release --locked --example ab --target-dir "$work/build"
            cp "$work/build/release/examples/ab" "$work/base-ab"
            rm -rf "$work/build" "$work/src"
            cd "$work"
            sha256sum base-ab > manifest
            echo "general-dispatch base $BASE pin $pin $(cat manifest)"
        ) >&2
        [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
        mv -T "$work" "$cache"
    fi
    (cd "$cache" && sha256sum --check --quiet manifest)
    exe="$cache/base-ab"
else
    exe=$ab
fi
if [[ $1 == validate ]]; then
    exec "$exe" validate --arms "$arm"
fi
case $t in
    4 | 8) n=4 ;;
    6 | 12) n=6 ;;
    16) n=8 ;;
    10 | 20) n=10 ;;
    *) exit 2 ;;
esac
mask="$("$ab" cores-list "$n")"
input=$file
if [[ $file == *.concat ]]; then
    # Every arm reads the same one file: the members' bytes in order, joined once into a
    # cache before this run's ab starts. (Corrected after the attempt
    # 20261219T135934Z-00b78383de72: there only the base's arms read a joined file, while the
    # pin's ab joined the members itself inside its timed region, which cost its whole-output
    # x4 cells 2-4% and about 40 MB; README.md, "Harness fault". bench-general-dispatch-x4-i9
    # measured the same cells on one prepared file.)
    flat="$root/target/general-dispatch-input/$(basename "${file%.concat}").bz2"
    if [[ ! -f $flat ]]; then
        mkdir -p "$(dirname "$flat")"
        (cd "$root" && while IFS= read -r m; do [[ -n $m ]] && cat "$m"; done < "$file") > "$flat.$$"
        mv "$flat.$$" "$flat"
    fi
    input=$flat
fi
exec taskset -c "$mask" "$exe" child "$arm" "$t" "$input"
