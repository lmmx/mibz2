#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?scratch};d=${2:?fixtures}
phys=0980f0681b518ba9a20cc73f819ab7edb46f0932
for id in "$phys" 97e537db228dbafdcd10e7d9c0d8f90bfc418cb2;do git cat-file -e "$id^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$id";done
bash fixture.sh "$w" "$d"
flags=(-O3 -std=c++20 -Wall -Wextra -Werror -pedantic)
for p in quick verify controls;do
  case $p in quick) file=quick.txt;;verify) file=checks.csv;;controls) file=first.csv;;esac
  g++ "${flags[@]}" "$p.cpp" -o "$w/$p"
  "$w/$p" "$w/marked.txt" |cmp - "$file"
done
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer other.cpp -o "$w/other"
"$w/other"|cmp - other.txt
g++ "${flags[@]}" -mpclmul -mavx2 -mbmi2 -I "$w/research/inverse-floor" stream.cpp -o "$w/stream"
"$w/stream" "$d/wiki.bz2" "$w/marked.txt" |cmp - stream.csv
python3 summary.py checks.csv|diff -u result.txt -
python3 summarize_stream.py stream.csv|diff -u actual.txt -
