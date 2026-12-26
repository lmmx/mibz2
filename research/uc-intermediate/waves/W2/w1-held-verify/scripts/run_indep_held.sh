#!/bin/sh
# Independent census on the HELD splits (x1 ord >= 117; distinct ord % 50 == 25). Run only after TRAIN reproduction.
cd /home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify
DATA=${UC_DATA:-/tmp/claude-0/s/999598212557/scratchpad/uc/data}
XH=$(python3 -c "import sys; sys.path.insert(0,'/home/user/mibz2/research/uc-intermediate/tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[1])))")
DH=$(python3 -c "import sys; sys.path.insert(0,'/home/user/mibz2/research/uc-intermediate/tools'); import blocks as B; print(' '.join(map(str,B.split('distinct')[1])))")
DD=$(python3 -c "import sys; sys.path.insert(0,'/home/user/mibz2/research/uc-intermediate/tools'); import blocks as B; print(' '.join(map(str,B.split('distinct')[0])))")
./indep/target/release/w1-held-indep "$DATA" x1 $XH > out/indep-x1-held.jsonl
./indep/target/release/w1-held-indep "$DATA" distinct $DH > out/indep-distinct-held.jsonl
./indep/target/release/w1-held-indep "$DATA" distinct $DD > out/indep-distinct-dev.jsonl
wc -l out/indep-*.jsonl
