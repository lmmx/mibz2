#!/bin/bash
# usage: spills.sh BINARY ; prints per run function: bytes, instrs, rsp-relative mem ops, loads of rsp, stores to rsp
B=$1
nm -C --size-sort -S $B | grep -E "::run_(split|packed)::<[468]>|open1::WalkCtx>::run::<4>" | while read addr size t name; do
  start=0x$addr; end=$(printf "0x%x" $((0x$addr + 0x$size)))
  d=$(objdump -d --no-show-raw-insn --start-address=$start --stop-address=$end $B | grep -P "^\s+[0-9a-f]+:")
  ins=$(echo "$d" | wc -l)
  rsp=$(echo "$d" | grep -c "(%rsp)")
  ld=$(echo "$d" | grep -P "\s(mov|add|sub|cmp|and|or|xor|lea)\w*\s+-?(0x[0-9a-f]+)?\(%rsp\)," | wc -l)
  st=$(echo "$d" | grep -P ",\s*-?(0x[0-9a-f]+)?\(%rsp\)$" | wc -l)
  echo -e "$name\tbytes=$((0x$size))\tinstrs=$ins\trsp_ops=$rsp\trsp_reads=$ld\trsp_writes=$st"
done
