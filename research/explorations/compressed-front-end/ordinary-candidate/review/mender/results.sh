#!/bin/bash
# candidate/results from the logs of this round
cd /home/user/mibz2/target/cfe-text; M=m; R=candidate/results; W=w
short() { sed -E 's#target/cfe-text/b/orders/(files/)?##; s#/home/user/mibz2/##g'; }
{ echo "against shipped, bytes or error and place; tests/run.py of ../join, 1 2 4 10 workers"; cat $M/exact.txt | grep -v "^/home\|^ended\|^all done" | cut -c1-420
  echo; echo "== every public way to decode (tests/api.sh)"; grep "damaged" $M/fast.log
  echo; echo "== memcheck, this decoder alone"; cat $M/memcheck.txt
  echo; echo "== suites: all targets; no default features; the features before these"; grep "Running\|^test result\|Doc-tests\|^==" $M/suite.txt | grep -B1 "[1-9][0-9]* passed\|^==" | grep -v "^--" | sed -E 's# \(/home.*##; s/; finished in.*//'
  echo; echo "== builds"; cat $M/builds.txt; } > $R/exact.txt
{ echo "peaks in bytes, shipped then this decoder; ../fused/memory/split.py (the pool's attempt alone) and peaks.py (the whole decode)"; grep -v "^ended" $M/mem1.txt | short | cut -c1-260
  echo; echo "== the attempt once more by a program that holds both decoders: the most bytes above shipped; then with a growing buffer counted with the old one"; python3 $W/most.py $W/pool-1.txt $W/pool-1-both.txt
  echo; echo "== the whole decode of three refused files that were above in three runs, 100 runs: how often each height (stock and null: shipped; before: the tree that the reviewers had)"; cut -c1-260 $W/dwhole.txt
  echo; echo "== before this round: the same of the files that were above then"; cat $M/dwhole.txt $M/dwhole2.txt | cut -c1-260
  echo; echo "== before this round: resident memory, kB: a program of its own for each decoder, a process a decode, small plain files (20 kB to 4 MB of text, cargo, rustc, wiki; levels 1, 5, 9; single and joined streams)"; echo "s,s: shipped against itself; s,o: this decoder as first built; s,t: as the reviewers had it. 'of files': pages of the program's own file, code and tables; anonymous: the rest at the highest"; cat $M/rss-own.txt; } > $R/memory-1.txt
{ cat $M/memory-n.head; for f in 2-0 4-0 10-0 2-4 4-4; do short < $M/memn-$f.txt | grep -v "^ended" | cut -c1-300; done
  echo; echo "== the two that were above by both and no neighbour of shipped's own, repeated"; cat $W/repeats.txt
  echo; echo "== the reviewers' files with lists and walks, 31 runs, without and with waits"; short < $W/reviewers-pool.txt | cut -c1-160
  echo; echo "== the reader (preader) and decode_parallel (par), a process a run, 31 runs: median and highest of this decoder and of shipped again, against shipped; the reviewers' files"; cut -c1-260 $W/pipe.txt
  echo; echo "== the same over all files at hand: 3 runs, then 31 of what was above by either"; for r in preader-2 preader-4 preader-10 par-2 par-4 par-10; do cut -c1-260 $W/routes-$r.txt; done
  echo; echo "== the reviewers' files, and random files: a worker's turns by its own processor time, so that neither the machine nor the other workers disturb the order (m/turned.py puts the turns into a copy)"; cut -c1-300 $M/own.txt
  echo; echo "== the same order of turns given to both, 8 to 60 orders a file: this decoder's peak less shipped's, the largest of all orders"; python3 $W/same.py; } > $R/memory-n.txt
{ sed -n 1,2p $M/prices.old; for f in $M/price-bt.txt $M/price-base-cargo.txt $M/price-new-text.txt $M/price-new-cargo.txt; do python3 $M/psum.py $f; done; echo; echo "before the walk's buffers were given back"; python3 $M/psum.py $M/price-final-text.txt; python3 $M/psum.py $M/price-final-cargo.txt; echo; echo "the others as they were priced before the pool was changed (their kernels are the same since)"; sed -n '3,$p' $M/prices.old | grep -v "text-11\|cargo-11"; } > $R/prices.txt
{ echo "tests/faults.py: 0 none planted, 1 to 110 one fault each, all on the tree as it is. \`Long\` with its fields in the other order does not compile (E0080, \`offsets!\`)."; echo; cat $M/faults-all.txt; } > $R/faults.txt
