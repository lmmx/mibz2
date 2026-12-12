#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh grades
"$d/grades-test" >grades-test.log
"$d/grades" "$d/floor/joined.bin" /tmp/wiki.raw >grades.tsv 2>grades.log
