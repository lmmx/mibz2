# sweep.sh BIN FROM TO CASES : seeds in both places and with three fills
cd /home/user/mibz2/target/cfe-fused/review/safety
for s in $(seq $2 $3); do
  AT_START=$((s%2)) FILLED=$(( (s%3==0)*0 + (s%3==1)*255 + (s%3==2)*1 )) SEED=$s CASES=$4 TOP=9 nice timeout 600 $1 ${T:-review_sequences} --nocapture > o.$$.txt 2>&1 || { echo "seed $s FAILED $?"; grep -a "panicked\|seed\|signal\|assert" -A3 o.$$.txt | head -8; }
  grep -a "^seed" o.$$.txt
done
