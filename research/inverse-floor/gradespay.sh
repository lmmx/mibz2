#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh gradespay
"$d/gradespay-test" >gradespay-test.log
"$d/gradespay" ../../corpora/wikidata.bz2 /tmp/wiki.raw "${1:-15}" "$d/floor/joined.bin" >gradespay.tsv 2>gradespay.log
