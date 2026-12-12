#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
d=${2:?absolute fixtures}
alt=${3:?absolute alternate file from ../width_choice/replay.sh}
test "$(sha256sum "$d/wiki.bz2"|cut -d ' ' -f1)" = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
test "$(sha256sum "$alt"|cut -d ' ' -f1)" = 5563e3a2a76e15132cb5f3568d2119f086cd121eb4001f2c3afd19741ab4c0a4
bash build.sh "$w" verify price
"$w/verify" "$d/wiki.bz2" "$alt" > "$w/audit.csv"
cmp "$w/audit.csv" audit.csv
python3 count.py "$w/audit.csv" > "$w/counts"
cmp "$w/counts" actual.txt
p=$w/research/inverse-floor
g++ -O1 -g -std=c++20 -mpclmul -mavx2 -mbmi2 -fno-omit-frame-pointer -fsanitize=address,undefined -Wall -Wextra -Werror -pedantic -I"$p" -I. verify.cpp -o "$w/san"
"$w/san"
for f in price confirm;do
    taskset -c "${CPU:-2}" "$w/price" "$d/wiki.bz2" > "$w/$f.csv"
    python3 score.py "$w/$f.csv"
done
