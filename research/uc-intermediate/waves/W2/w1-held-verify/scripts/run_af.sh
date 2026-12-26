#!/bin/sh
# W1 alternate-factorizations scripts, unchanged: TRAIN 13-block reproduction, then x1 HELD and distinct HELD.
W1=/home/user/mibz2/research/uc-intermediate/waves/W1/alternate-factorizations
O=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify/out
R=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify/repro
T="/home/user/mibz2/research/uc-intermediate/tools"
cd "$W1"
IDS="0 10 20 30 40 50 60 70 80 90 100 110 116"
python3 phase_cross.py $IDS > $R/phase_cross_train13.tsv
python3 band_edges.py $IDS > $R/band_edges_train13.tsv
XH=$(python3 -c "import sys; sys.path.insert(0,'$T'); import blocks as B; print(' '.join(map(str,B.split('x1')[1])))")
DH=$(python3 -c "import sys; sys.path.insert(0,'$T'); import blocks as B; print(' '.join(map(str,B.split('distinct')[1])))")
python3 band_edges.py $XH > $O/band_edges_x1_held.tsv
SSET=distinct python3 band_edges.py $DH > $O/band_edges_distinct_held.tsv
python3 phase_cross.py $XH > $O/phase_cross_x1_held.tsv
SSET=distinct python3 phase_cross.py $DH > $O/phase_cross_distinct_held.tsv
wc -l $O/*held.tsv
