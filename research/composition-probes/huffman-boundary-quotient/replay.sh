#!/usr/bin/env bash
set -euo pipefail
src=$(realpath "$1")
root=$(realpath -m "$2")
mkdir "$root"
d=$root/work
mkdir "$d"
ln -s "$src" "$root/wiki"
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $root/wiki" | sha256sum -c
bzip2 -dc "$root/wiki" >"$root/ref"
echo "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  $root/ref" | sha256sum -c
cd "$(dirname "$0")"
python3 -B stage.py "$d/census" census >"$d/census.build" 2>&1
"$d/census/probe" "$root/wiki"
bash group.sh "$d" stock 53 63
python3 screen.py "$d" s1 11 612839 stock 53 63
bash group.sh "$d" 53b 53xb 53x 63x 53xv
python3 screen.py "$d" s2 11 248675 stock 53b 53xb 53x 63x
bash group.sh "$d" stockr 53xr 63xr
python3 screen.py "$d" s3 11 642888 stockr 53xr 63xr
bash group.sh "$d" 63xt 72xt 81xt
python3 screen.py "$d" s4 11 173751 stock 63x 63xt 72xt 81xt
bash group.sh "$d" stockp 53xp 63xp 81xtp
bash verify.sh "$d" stockp 53xp 63xp 81xtp
