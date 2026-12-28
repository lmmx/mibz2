cd /home/user/mibz2/target/cfe-fused/review/answers
export REAL=raw/wd:raw/wd:raw/tx:raw/cg:raw/rn
SMALL=1 nice log/probe1 11 0 100000 any 1 > log/p-small.txt 2>&1
nice log/probe1 12 0 15000 any 1 > log/p-l1.txt 2>&1
nice log/probe1 13 0 8000 any 23 > log/p-l23.txt 2>&1
nice log/probe1 14 0 2500 any 9 > log/p-l9.txt 2>&1
nice log/probe1 15 0 400000 raw > log/p-raw.txt 2>&1
SMALL=1 nice log/checked1 201 0 6000 any 1 > log/small-any.txt 2>&1
nice log/checked1 202 0 1500 any 1 > log/l1-any.txt 2>&1
nice log/checked1 204 0 500 sound 1239 > log/l1239-sound.txt 2>&1
nice log/release1 203 0 1200 sound 2 > log/l2-sound.txt 2>&1
nice log/release1 205 0 5000 any 1 > log/l1-any-r.txt 2>&1
echo done > log/camp2.done
