#!/bin/bash
# trace.sh NAME PROGRAM ARG... : a trace into t/NAME.t
export VALGRIND_OPTS=--vex-guest-chase=no TMPDIR=/home/user/mibz2/target/cfe-wave3/red/t
cd /home/user/mibz2/target/cfe-wave3/red
n=$1; shift
nice -n 10 /home/user/mibz2/target/cfe-sim/release/trace t/$n.tmp "$@" > t/$n.log 2>&1 && mv t/$n.tmp t/$n.t || echo "FAIL $n"
