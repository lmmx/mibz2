#!/bin/bash
# Input is the new absolute directory made by partial_prepare.sh.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
z=$1
p="$z"/research/composition-probes/rank-issue-lead
f="$z"/research/inverse-floor
flags=(-std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -O3 -I"$f" -I"$p")
prog="$z"/target/floor/reorder.bin
echo "9ba70ae13879937e66db19905791cf23be81731e040f24745bbc7db8f8d4e1c7  $prog" | sha256sum -c -
work=$(mktemp -d "$z"/target/meaning.XXXXXX)
echo "Writing evidence in $work"
cd "$work"
mkdir results
for name in clearance_check capacity_check; do
    python3 -B "$here/$name.py" | diff - "$here/$name.txt"
done
for name in settle mature time_slots; do
    g++ "$here/$name.cpp" "${flags[@]}" -o "$name"
    "./$name" "$prog" > "results/$name.txt" 2>"results/$name.log"
    if test "$name" = time_slots; then
        ./time_slots "$prog" limited >results/limited.txt 2>results/limited.log
        python3 -B "$here/slots_stats.py" "$p/results/costs.tsv.gz" results/time_slots.txt results/limited.txt | diff - "$here/slots_stats.txt"
    else
        python3 -B "$here/settle_stats.py" "$p/results/costs.tsv.gz" "results/$name.txt" | diff - "$here/$name"_stats.txt
    fi
done
sha256sum -c "$here/tables.sha256"
