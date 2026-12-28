#!/bin/bash
# the frozen tree, the rest: faults of the pool, a planted order of fields, what the shipped worker holds, memcheck, prices, resident memory,
# the same orders of turns, further made files, the files that were flagged
cd /home/user/mibz2; T=target/cfe-text; M=$T/m; E=target/cfe-wt4/research/explorations/compressed-front-end; export JOIN=$PWD/$E/join JOIN_BUILD=$PWD/$T/b/join PYTHONDONTWRITEBYTECODE=1
( python3 $T/candidate/tests/faults.py $T/tree $T/b/faults 0 76 83 84 85 86 87 88 89 90 91 92
  echo "== the pair's fields in the other order"; cd $T/b/faults/tree; python3 - <<'Q'
f='src/runs/windows.rs'; s=open(f).read(); a="    at: u32,\n    rows: u32,\n}"; assert s.count(a)==1
open(f,'w').write(s.replace("    /// its literal's number in the batch\n"+a,"    rows: u32,\n    /// its literal's number in the batch\n    at: u32,\n}"))
Q
  CARGO_TARGET_DIR=../build cargo build --offline --lib -j 2 2>&1 | grep -A3 "^error" ) > $M/faults-4.txt 2>&1; rm -rf $T/b/faults
bash $T/candidate/tests/shipped_held.sh $T/tree $T/b/held > $M/held.txt 2>&1; rm -rf $T/b/held
( for f in $T/b/join/in/{text,binary,noise,wiki,dna,flushed}-1.bz2 $T/b/orders/files/order-1-[1-9].bz2 $T/a-answers/in/*.bz2; do [ $(stat -c %s $f) -gt 600000 ] && continue
  echo "$(basename $f): $(valgrind -q --error-exitcode=9 $T/b/join/bin/ours once 1 $f 2>&1 | head -4 | cut -c1-120) ended $?"; done
  echo "damaged: $(valgrind -q --error-exitcode=9 $T/b/join/bin/ours damage 911 0 60 $T/b/join/in/{text,binary,wiki,flushed}-1.bz2 > /dev/null 2> $M/vg.err; echo ended $?), $(wc -l < $M/vg.err) lines of the checker" ) > $M/memcheck.txt 2>&1
( W=$T/b/price; mkdir -p $W/bin; python3 $T/candidate/make.py --marks $W/tree; (cd $W/tree; CARGO_TARGET_DIR=/home/user/mibz2/$W/build cargo build --release --example cfe --offline -j 2 2>&1 | grep -E "^error|Finished"); cp $W/build/release/examples/cfe $W/bin/ours-cfe; rm -rf $W/build
  export TOP=$PWD; for c in text cargo; do sh $T/candidate/price.sh $W ours $c 10 11 -- l3=90 > $M/price-final-$c.txt 2>&1; done; rm -rf $W ) > $M/price-final.txt 2>&1
echo done
