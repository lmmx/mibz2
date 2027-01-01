#!/usr/bin/env bash
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
python3 -B "$p/component_audit.py" E3 raw_lanes run_out_u16_const_bits spell_inline_long_avx2 crc::clmul_update
python3 -B "$p/lanes.py" > "$p/evidence/E3-hot.txt"
for case in D:wiki J:wiki J:h06 D:h06; do
    layout=${case%:*}
    cell=${case#*:}
    src="$S/dump"
    if [[ $cell == h06 ]]; then src="$S/dump-h06"; fi
    taskset -c 2 "$S/E3-$layout/clock" "$src" "$layout" "$cell" > "$p/evidence/E3-$layout-$cell.txt"
done
