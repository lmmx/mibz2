#!/bin/bash
# arm.sh OUT < arms ("TRACE/name VAR=x ..."): two at a time
cd "$(dirname "$0")"; xargs -P${P:-3} -d'\n' -I{} bash -c 'read -r n r <<< "$1"; t=${n%%/*}; printf "%-26s %s\n" "$n" "$(env PB=1.34 FB=2.29 N=${N:-180} $r rp/stage3 $t/b2.u32 $t/b2.idx $t/b2.seq 2>&1)"' _ {} | tee -a "$1"
