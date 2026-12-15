#!/bin/bash
# Inputs are the directory made by ../meaning/partial_prepare.sh and
# the decompressed single registered file, both absolute paths.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
z=$1
ans=$2
p="$z"/research/composition-probes/rank-issue-lead
f="$z"/research/inverse-floor
flags=(-std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -O3 -I"$f" -I"$p")
prog="$z"/target/floor/reorder.bin
echo "9ba70ae13879937e66db19905791cf23be81731e040f24745bbc7db8f8d4e1c7  $prog" | sha256sum -c -
echo "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  $ans" | sha256sum -c -
work=$(mktemp -d "$z"/target/three.XXXXXX)
echo "Writing evidence in $work"
cd "$work"
mkdir results
python3 -B "$here/carry_bound.py" | diff - "$here/carry_bound.txt"
for name in colour_check colour_tight palette colour_test scale_test triple_test one_time; do
    g++ "$here/$name.cpp" "${flags[@]}" -o "$name"
    case $name in
        one_time)
            if test "$#" -ge 3; then
                for i in 0 1; do
                    taskset -c "$3" ./one_time "$prog" "$ans" "$i" 8 >"results/one$i.csv" 2>"results/one$i.log"
                    python3 -B "$here/one_stats.py" "results/one$i.csv" >"results/one$i.txt"
                done
            fi
            ;;
        colour_check|colour_tight|palette)
            "./$name" "$prog" >"results/$name.txt" 2>"results/$name.log" ;;
        *)
            "./$name" "$prog" "$ans" >"results/$name.txt" 2>"results/$name.log" ;;
    esac
done
python3 -B "$here/colour_stats.py" results/colour_check.txt | diff - "$here/colour_stats.txt"
python3 -B "$here/one_stats.py" results/{colour_test,scale_test}.txt | diff - "$here/one_checks.txt"
python3 -B "$here/triple_stats.py" results/{triple_test,palette,colour_tight}.txt | diff - "$here/triple_stats.txt"
sha256sum -c "$here/tables.sha256"
