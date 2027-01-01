#!/usr/bin/env bash
set -euo pipefail
work=$(realpath "$1")
dir=$(realpath "$2")
cd "$work"
ulimit -c 0
for variant in baseD reuseD RD; do
    trace="$dir/pressure-$variant.log"
    status=0
    taskset -c 4 strace -T -e trace=mmap,munmap,mremap,brk -o "$trace" prlimit --as=62914560:62914560 -- "./$variant.pressure" || status=$?
    echo "$variant status $status"
done
