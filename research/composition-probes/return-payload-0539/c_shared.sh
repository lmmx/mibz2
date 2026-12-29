#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
out=$1
# Same process and flags, each quantum runs one additional arm.
RP_ARM=c3 bash "$D/shared.sh" "$out"
python3 "$D/c_shared_price.py" "$out"
