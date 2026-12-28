#!/bin/bash
# trace.sh MODE SEED CASES WHAT STACKBYTES
B=/home/user/mibz2/target/cfe-text/a-safety/build/release; O=/home/user/mibz2/target/cfe-text/a-safety/tr/$4-$1-$2
nice $B/tr $1 $2 $3 $4 > $O.native 2>&1 || { tail -3 $O.native; exit 1; }
mkfifo $O.fifo; nice valgrind --tool=lackey --trace-mem=yes --log-file=$O.fifo $B/tr $1 $2 $3 $4 > $O.out 2>$O.err &
# (the program's lines come after the trace: they are what its own run says, but for the stack)
cat $O.fifo | nice $B/seen $O.native $5 > $O.seen; wait; rm $O.fifo; tail -1 $O.out; wc -l $O.seen
