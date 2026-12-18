set -e
cd /home/user/wlc
for b in def jcc; do for a in s8q32 s8q16 s12q16 s16q16 g16q16; do EXAMPLE=wide_lane_chase ./research_build.sh $a $b; echo built $a $b; done; done
