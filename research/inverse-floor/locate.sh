#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic locate.cpp locate.S -o "$d/locate"
for name in absolute indexed indexed32 masked; do
    objdump -d --disassemble="$name" "$d/locate" |sed -n "/<$name>:/,/ret/p" |sed 's/^[ ]*[a-f0-9]*://'
done >locate.asm
"$d/locate" "$d/floor/room.bin" >locate.tsv
