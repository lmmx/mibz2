#!/usr/bin/env bash
set -euo pipefail
arm=${1:-E3}
p=$(cd "$(dirname "$0")" && pwd)
python3 -B "$p/component_audit.py" "$arm" raw_lanes run_out_u16_const_bits spell_inline_long_avx2 crc::clmul_update
python3 -B "$p/lanes.py" "$arm" > "$p/evidence/${arm}-hot.txt"
if [[ $arm == E4 ]]; then
    python3 -B "$p/flush_audit.py" > "$p/evidence/E4-flush.txt"
fi
for case in D:wiki J:wiki J:h06 D:h06; do
    layout=${case%:*}
    cell=${case#*:}
    src="$S/dump"
    if [[ $cell == h06 ]]; then src="$S/dump-h06"; fi
    taskset -c 2 "$S/${arm}-$layout/clock" "$src" "$layout" "$cell" > "$p/evidence/${arm}-$layout-$cell.txt"
done
