#!/bin/bash
# sweep.sh BLOCKS -- lines of options on stdin, the name first
cd /home/user/mibz2/target/cfe-wave3/merge
mapfile -t rows
for b in $1; do echo "== $b"; for r in "${rows[@]}"; do set -- $r; n=$1; shift; nice -n 10 b/release/msim t/$b.t name=$n "$@"; done; done
