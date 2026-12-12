#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh sailpay
"$d/sailpay-test"
"$d/sailpay" ../../corpora/wikidata.bz2 /tmp/wiki.raw "${1:-15}" "$d/floor/"{sail.bin,pivot.bz2,pivot.raw} >sailpay.tsv 2>sailpay.log
