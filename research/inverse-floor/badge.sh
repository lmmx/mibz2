#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic badge_test.cpp -o "$d/badge-test"
"$d/badge-test" >badge_test.log
for sym in residue32 chosen64 project32 project64;do
  objdump -d -Mintel --no-show-raw-insn --disassemble="$sym" "$d/badge-test" |sed -n "/<$sym>:/,/^$/p"|sed -E 's/^[[:space:]]+[0-9a-f]+:[[:space:]]+//;s/[[:space:]]*#.*//'
done >badge.s
grep -ci 'pclmul' badge.s
