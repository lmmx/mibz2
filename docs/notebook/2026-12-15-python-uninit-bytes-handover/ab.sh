S=/tmp/claude-0/s/872143157901/scratchpad
C=/home/user/mibz2/corpora/wikidata.bz2
cd $S
for r in 1 2 3 4 5 6 7; do
 for t in 1 4; do
  for op in decompress open_read raw_read read_1m lines; do
   for v in base cand; do
    if [ $(( (r + t) % 2 )) = 0 ]; then vv=$v; else [ $v = base ] && vv=cand || vv=base; fi
    echo "$vv r$r $($S/venv-$vv/bin/python $S/one.py $op $C $t)"
   done
  done
 done
done
