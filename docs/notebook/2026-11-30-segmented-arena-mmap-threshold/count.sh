#!/usr/bin/env bash
# Count anonymous read-write mmaps, munmaps and 1136 KiB SegScratch arena maps for one
# 8-worker decode. Usage: count.sh BIN FILE.bz2 [THRESHOLD]   (THRESHOLD unset: glibc's
# dynamic threshold; set: MALLOC_MMAP_THRESHOLD_, which also turns the dynamic ratchet off)
set -eu
bin=$1; f=$2; thr=${3:-}
out=$(mktemp)
if [ -n "$thr" ]; then env MALLOC_MMAP_THRESHOLD_="$thr" strace -f -qq -e trace=mmap,munmap,mremap -o "$out" "$bin" "$f" 8 2>/dev/null
else strace -f -qq -e trace=mmap,munmap,mremap -o "$out" "$bin" "$f" 8 2>/dev/null; fi
a=$(grep -c "mmap(NULL, [0-9]*, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS, -1" "$out" || true)
u=$(grep -c "munmap(" "$out" || true)
s=$(grep -c "mmap(NULL, 1163264," "$out" || true)
echo "$a/$u/$s"; rm -f "$out"
