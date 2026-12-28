#!/bin/bash
# trace2.sh MODE SEED CASES WHAT STACKBYTES : as trace.sh, the stack's array at the address of the run before
B=/home/user/mibz2/target/cfe-text/a-safety/build/release; O=/home/user/mibz2/target/cfe-text/a-safety/tr/$4-$1-$2
mkfifo $O.fifo; nice valgrind --tool=lackey --trace-mem=yes --log-file=$O.fifo $B/tr $1 $2 $3 $4 > $O.out2 2>$O.err &
cat $O.fifo | nice $B/seen $O.out $5 > $O.seen; wait; rm $O.fifo; diff <(grep "tile\|list" $O.out) <(grep "tile\|list" $O.out2) > /dev/null && echo same stack; wc -l $O.seen
