cd /home/user/mibz2/target/cfe-fused/review/safety
for f in ${1:-0 1 2 3 4 5 6 7 8 9 10 11 12}; do
  r=missed
  for s in $(seq ${2:-1} ${3:-6}); do
    FAULT=$f CHECK=${CHECK:-0} AT_START=$(((s+1)%2)) FILLED=$(((s%3==0)*0+(s%3==1)*255+(s%3==2)*1)) SEED=$s CASES=${4:-300} TOP=9 timeout 100 nice ./rev-bad ${T:-review_sequences} --nocapture > f.txt 2>&1; c=$?
    [ $c = 0 ] || { r="seed $s exit $c: $(grep -a -m1 -A1 'panicked' f.txt | cut -c1-200 | tr '\n' ' ') $(grep -a -m1 signal f.txt)"; break; }
  done
  echo "fault $f: $r"
done
