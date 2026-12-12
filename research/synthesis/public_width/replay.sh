#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?scratch};d=${2:?fixtures}
export PYTHONDONTWRITEBYTECODE=1
python3 score.py|diff -u price.txt -
python3 direction.py|diff -u direction.txt -
bash build.sh "$w"
bash test.sh "$w"
python3 compare.py "$w" "$d" verify time
python3 score.py
bash backward.sh "$w" "$d"
