# successes of N trials by address-space limit
S=/tmp/claude-0/s/453378708451/scratchpad; F=/home/user/mibz2/corpora/wikidata.bz2; W=$1; N=$2; shift 2
for m in "$@"; do printf 'workers %s limit %s MB' $W $m; for a in stock v2 fp; do k=0; q=0; for i in $(seq $N); do o=$( (ulimit -v $((m*1024)); $S/tgt-b-$a/release/r_$a $F $W 1) 2>/dev/null | tail -n1); case "$o" in *40382fa4613ca1ba*fallback\ false*) k=$((k+1));; *40382fa4613ca1ba*) q=$((q+1));; *hash*) echo WRONG;; esac; done; printf ' | %s ok %s/%s fell back %s' $a $k $N $q; done; echo; done
