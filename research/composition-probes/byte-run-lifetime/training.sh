#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
exe="$1/meterD.bin"
data=../../../corpora/wikidata.bz2
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $data" | sha256sum -c -
mkdir -p "$2"
echo 'mode,round,stage,calls,bytes,ns,user_us,sys_us,minor,major' > "$2/train.csv"
for mode in fresh reserve touch zero reuse micro; do
    taskset -c 2 "$exe" "$data" "$mode" 209700196 8 >> "$2/train.csv" 2>> "$2/ops.log"
done
strace -T -e trace=mremap,munmap,mmap,brk -o "$2/trace.log" taskset -c 2 "$exe" "$data" fresh 209700196 2 >/dev/null
