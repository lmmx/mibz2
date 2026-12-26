#!/bin/bash
# arm.sh OUT < arms
O=$(realpath $1); cd SCRATCH/proto; xargs -P${P:-2} -d'\n' -I{} bash -c 'read -r n r <<< "$1"; t=${n%%/*}; printf "%-26s %s\n" "$n" "$(env TMAP=../wave3/beyond/t3.f4 PB=1.34 FB=2.29 N=${N:-180} $r ../wave3/beyond/${BIN:-beyond4} $t/b2.u32 $t/b2.idx $t/b2.seq 2>&1)"' _ {} | tee -a "$O"
