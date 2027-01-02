#!/bin/bash
# go.sh ARMS OUT BIN : one arm at a time
D=/tmp/claude-0/s/453378708451/scratchpad/check/replay; cd /tmp/claude-0/s/453378708451/scratchpad/proto
while read -r n r; do [ -z "$n" ] && continue; t=${n%%/*}; s=$(date +%s)
printf "%-26s %s\n" "$n" "$(env DETAIL=1 PB=1.34 FB=2.29 N=180 $r $D/$3 $t/b2.u32 $t/b2.idx $t/b2.seq 2>&1)" >> $D/$2; echo "$n $(( $(date +%s)-s )) s" >> $D/log; done < $D/$1
