P=/tmp/cfe/wave1/calibrate; cd $P
one() { CFE_ARM=$1 ./go.sh ju-$1 t-jumps/release/symbol-counted-jumps 0 A cut2.dump; }
(one A; one D4) & (one O1; one D2) & (one O2; one P0) & (one D1; one P) & wait
