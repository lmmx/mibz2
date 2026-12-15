#!/bin/bash
# Run in this directory. Publish logs outside an existing evidence checkout.
set -eu
p=$1
w=$2
mkdir -p "$p"
p=$(realpath "$p")
bzip2 -dc "$w" > "$p/ref"
cat "$w" "$w" "$w" "$w" > "$p/x4"
python3 native.py stock "$p/stock"
python3 owned.py "$p/owned"
python3 own.py "$p" "$p/x4" "$p/ref" 4 24 178934 stock:0 stock+h:0 owned:42 owned+h:42 owned:41 owned+h:41 >"$p/balance.log"
python3 own.py "$p" "$p/x4" "$p/ref" 4 40 910327 owned:42 owned+h:42 >"$p/pool-recheck.log"
python3 ownstats.py "$p/balance.log" "$p/pool-recheck.log"
