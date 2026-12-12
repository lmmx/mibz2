#!/usr/bin/env bash
set -euo pipefail
d=$PWD
cd "${1:?scratch}"
data=${2:?fixtures}
for arm in tour_sk epoch_sk pair_sk pad_sk
do
    valgrind ${VG_OPTIONS:-} --tool=callgrind --callgrind-out-file="$arm.cg" "./$arm" "$data/wiki.bz2" verify check
    cmp check "$data/gold"
    callgrind_annotate --inclusive=yes --auto=no "$arm.cg" |sed -n '1,55p' |sed 's/[[:blank:]]*$//' > "$d/$arm.ir"
done
