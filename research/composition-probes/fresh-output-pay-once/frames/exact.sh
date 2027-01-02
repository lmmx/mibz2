# exact.sh ARM...: every file at 1, 4 and 10 workers, two calls, against x.stock.*
S=/tmp/claude-0/s/453378708451/scratchpad; cd $S/bench
for a in "$@"; do for w in 1 4 10; do for f in $(cat files); do printf '%s ' $(basename $f); $S/tgt-b-$a/release/r_$a $f $w 2 | tr '\n' ' '; echo; done > x.$a.$w; done; done
