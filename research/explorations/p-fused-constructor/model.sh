#!/usr/bin/env bash
# WORK, RESULTS as join/meter/env.sh. Usage: model.sh ARM TREE [wikidata|h06 ...]
set -euo pipefail
here=$(cd "$(dirname "$0")/../compressed-front-end/join/meter" && pwd)
. "$here/env.sh"
arm=$1 tree=$2
shift 2
[[ $# -gt 0 ]] || set -- wikidata h06
[[ $(rustc -V) == 'rustc 1.99.1 (58cf8f9c3 2026-10-13)' ]]
[[ $(valgrind --version) == valgrind-3.22.0 ]]
bash "$(dirname "$0")/marked.sh" "$arm" "$tree"
bin=$work/bin/$arm
out=$results/$arm
sha256sum "$bin/run" "$work/build/price/release/price" "$work/vg/steps-amd64-linux" >"$out/programs.sha256"
for s in "$@"; do
    case $s in
        wikidata) expected=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 ;;
        h06) expected=0b33ed223416946cc086ec44be91cea7acc9a8afa1aa119670ea6d884bc7ee69 ;;
        *) exit 2 ;;
    esac
    input=$(file "$s")
    echo "$expected  $input" | sha256sum -c -
    "$bin/run" bits "$input" | cmp - "$work/lists/$s.bits"
    oracle=$work/lists/$s.raw
    if [[ ! -e $oracle ]]; then
        bzip2 -dc "$input" >"$oracle.tmp"
        mv "$oracle.tmp" "$oracle"
    fi
    case $s in
        wikidata) raw=3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf ;;
        h06) raw=a9ba1a83d73c0844342c7aa369b6cd30a3b6a5f62d0f08a53f465355360b8db3 ;;
    esac
    echo "$raw  $oracle" | sha256sum -c -
    "$bin/run" check "$input" "$oracle" >"$out/$s.check"
    WARM=1 python3 -B "$here/plan.py" "$s" "$work/lists" model |
    while read -r kind key args; do
        grep -qsF "$key"$'\t' "$out/model.tsv" || echo "$arm $kind $key $args"
    done | xargs -r -P "${JOBS:-2}" -L1 "$here/unit.sh"
done
