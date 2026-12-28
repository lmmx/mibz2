#!/bin/bash
cd /home/user/mibz2; T=target/cfe-text; M=$T/m
( cd $T/tree; CARGO_TARGET_DIR=/home/user/mibz2/$T/b/t cargo test --offline --release -j 2 --lib 2>&1 | grep -E "^test result|^test .* FAILED|^error"; rm -rf ../b/t ) > $M/suite-last.txt 2>&1
( for f in $T/b/join/in/{text,binary,noise,wiki,dna,flushed}-1.bz2 $T/b/orders/files/order-1-[1-9].bz2 $T/a-answers/in/*.bz2; do [ $(stat -c %s $f) -gt 600000 ] && continue
  valgrind -q --log-file=$M/vg.log --error-exitcode=9 $T/b/join/bin/ours whole 1,2 $f > $M/vg.out 2>&1; e=$?; echo "$(basename $f): ended $e, $(wc -l < $M/vg.log) lines of the checker | $(head -1 $M/vg.out | cut -d: -f2- | cut -c1-90)"; done
  valgrind -q --log-file=$M/vg.log --error-exitcode=9 $T/b/join/bin/ours damage 911 0 60 $T/b/join/in/{text,binary,wiki,flushed}-1.bz2 > $M/vg.out 2>&1; e=$?; echo "60 damaged copies: ended $e, $(wc -l < $M/vg.log) lines of the checker, $(wc -l < $M/vg.out) answers" ) > $M/memcheck.txt 2>&1; rm -f $M/vg.*
echo done
