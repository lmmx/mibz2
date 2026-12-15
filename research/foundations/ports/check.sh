#!/bin/bash
# Use an exact baseline checkout and an empty scratch directory elsewhere.
# Optional third argument is an allowed CPU number for the paid diagnostic.
set -euo pipefail
cd "$(dirname "$0")"
root=$1
d=$2
export PYTHONPATH=../lastbit
mkdir "$d"
echo "Writing trials in $d"
rflags=(--edition=2021 -O)
rustc "${rflags[@]}" --crate-type rlib --crate-name mibz2 "$root"/src/lib.rs -o "$d/libmibz2.rlib"
rustc "${rflags[@]}" ../lastbit/readpair.rs --extern mibz2="$d/libmibz2.rlib" -o "$d/readpair"
python3 -B binary_ports.py | diff - binary_ports.txt
python3 -B ports_check.py --verify "$d/readpair" --save "$d/streams" | diff - ports_check.txt
bzip2 -t "$d/streams"/*.bz2
(cd "$d/streams"; sha256sum *.bz2) | diff - ports_hash.txt
flags=(-std=c++20 -march=skylake -Wall -Wextra -Werror -pedantic -O3)
g++ "${flags[@]}" socket_read.cpp -o "$d/socket_read"
python3 -B socket_check.py "$d/socket_read" --verify "$d/readpair" | diff - socket_check.txt
g++ "${flags[@]}" -O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all socket_read.cpp -o "$d/socket_san"
python3 -B socket_check.py "$d/socket_san" | diff - socket_check.txt
echo "All deterministic comparisons passed"
if test "$#" -lt 3; then exit; fi
rustc "${rflags[@]}" --crate-type rlib --crate-name mibz2 -Ctarget-cpu=skylake "$root"/src/lib.rs -o "$d/libmibz2_matched.rlib"
for variant in base target matched; do
    suffix=""
    opt=()
    if test "$variant" != base; then suffix="_matched"; fi
    if test "$variant" = matched; then opt=(-DSOCKET_MATCH); fi
    rustc "${rflags[@]}" -Ctarget-cpu=skylake --crate-type staticlib --extern mibz2="$d/libmibz2$suffix.rlib" socket_ffi.rs -o "$d/libst.a"
    g++ "${flags[@]}" "${opt[@]}" socket_time.cpp "$d/libst.a" -ldl -lpthread -lm -o "$d/$variant"
done
for job in base0 base1 target0 matched0 matched1 target1; do
    variant=${job%?}
    turn=${job: -1}
    taskset -c "$3" "$d/$variant" "$d/streams" "$turn" 16 >"$d/$job.csv"
    python3 -B socket_stats.py "$d/$job.csv" >"$d/$job.txt"
    echo "$job"
    head -n 11 "$d/$job.txt" | grep -E '^A/[FRN] '
done
