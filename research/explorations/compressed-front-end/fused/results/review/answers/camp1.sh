cd /home/user/mibz2/target/cfe-fused/review/answers
export REAL=raw/wd:raw/wd:raw/tx:raw/cg:raw/rn
SMALL=1 nice log/checked1 201 0 12000 any 1 > log/small-any.txt 2>&1
nice log/checked1 202 0 1500 any 1 > log/l1-any.txt 2>&1
nice log/release1 203 0 1200 sound 2 > log/l2-sound.txt 2>&1
nice log/checked1 204 0 600 sound 1239 > log/l1239-sound.txt 2>&1
nice log/release1 205 0 6000 any 1 > log/l1-any-r.txt 2>&1
echo done > log/camp1.done
