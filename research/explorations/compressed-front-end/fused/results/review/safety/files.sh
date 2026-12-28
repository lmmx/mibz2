cd /home/user/mibz2
G=target/cfe-fused/review/safety/rev-guard
r() { echo "$*" | cut -c1-60; timeout 900 nice $G "$@" 2>&1 | tail -3 | cut -c1-300; }
AT_START=0 FILLED=0 r 1,4 11 4 target/cfe-fused/mem/tiny/*.bz2
AT_START=1 FILLED=1 r 1,4 12 2 target/cfe-fused/mem/tiny/*.bz2
AT_START=0 FILLED=0 r 1,3 13 2 target/cfe-fused/mem/made/*.bz2
AT_START=1 FILLED=255 r 2 14 1 target/cfe-fused/mem/made/*.bz2
AT_START=0 FILLED=0 r 1,2 15 3 target/verify-repair/made/*.bz2
AT_START=1 FILLED=0 r 2 16 1 target/verify-repair/made/*.bz2
AT_START=0 FILLED=0 r 2 17 1 target/cfe-fused/mem/jb/in/*.bz2
AT_START=0 FILLED=0 r 1,4 18 1 corpora/other/*.bz2
AT_START=1 FILLED=2 r 4 18 0 corpora/other/*.bz2 target/cfe-join/in/h06.bz2
echo end
