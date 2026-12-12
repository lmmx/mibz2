#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute path}
data=${2:?data}
d=$PWD
cd "$w"
for arm in tour borrow short
do
   valgrind --tool=callgrind --callgrind-out-file="$arm.cg" "./$arm" "$data/wiki.bz2" verify "$arm.b" 2>"$arm.log"
   cmp "$arm.b" gold
   callgrind_annotate --inclusive=yes --auto=no "$arm.cg" | sed -n '1,85{s/[[:space:]]*$//;p;}' | sed '${/^$/d;}' > "$d/$arm.ir"
   grep -E 'TOTALS|Kernel|Book|Segments|OpenCells' "$d/$arm.ir" | cut -c1-150
done
