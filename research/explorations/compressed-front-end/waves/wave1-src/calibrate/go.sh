#!/bin/bash
# go.sh NAME BINARY ENV... -- ARGS: trace, then the shipped model
P=/tmp/cfe/wave1/calibrate; T=/home/user/mibz2/target/cfe-sim/release
n=$1; shift
[ -f $P/runs/$n.t ] || $T/trace $P/runs/$n.t "$@" > $P/runs/$n.log 2>&1
$T/sim $P/runs/$n.t > $P/runs/$n.sim
