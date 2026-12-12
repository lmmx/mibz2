#!/usr/bin/env bash
set -eu
w=${1:?scratch}
data=${2:?data}
shift 2
d=$(cd "$(dirname "$0")"/../diagonal && pwd)
test "$(sha256sum "$data/wiki.bz2" | cut -d ' ' -f1)" = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
bzip2 -dc "$data/wiki.bz2" > "$w/gold"
mapfile -t sizes < <(tail -n+2 "$d/projection.csv"|cut -d, -f8)
for arm; do
    echo "$arm"
    "$w/$arm" "$data/wiki.bz2" verify "$w/check"
    cmp "$w/gold" "$w/check"
    flags=()
    if [[ "$arm" = *_sk ]]; then flags=(-C target-cpu=skylake);fi
    rustc --edition=2021 -C opt-level=3 -C codegen-units=1 "${flags[@]}" "$d/certify.rs" --extern "mibz2=$w/lib$arm.rlib" -o "$w/certify"
    "$w/certify" "$data/wiki.bz2" "$w/gold" "${sizes[@]}"
done
