#!/bin/bash
# trace.sh DIR TRACE FILTER: DIR holds wN.raw.bz2 (14.2 MB of the pinned Wikidata x1 output from byte N * 52,000,000,
# compressed with bzip2 -9). Writes wN.bin (records), nN.reg (named regions, native) and wN.reg (addresses, traced).
cd "$1" || exit 1
for i in 0 1 2 3; do
  "$2" w$i.raw.bz2 14200000 > n$i.reg
  rm -f f$i; mkfifo f$i
  "$3" 200000000 < f$i > w$i.bin &
  valgrind --tool=lackey --trace-mem=yes --basic-counts=no --log-file=f$i "$2" w$i.raw.bz2 14200000 bare > w$i.reg 2> w$i.err &
done
wait
