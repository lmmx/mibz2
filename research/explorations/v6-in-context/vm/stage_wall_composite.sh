set -euo pipefail
S=${SCRATCH:?set SCRATCH to a work directory}; R=$(git rev-parse --show-toplevel); A=$R/research/explorations/v6-in-context/arms
for a in base v6b t5 v6b_t5; do
  d=$S/vmst-$a; rm -rf $d; git -C $R worktree remove --force $d 2>/dev/null || true
  git -C $R worktree add -q --detach $d origin/master
  case $a in v6b) git -C $d apply $A/v6b.patch;; t5) git -C $d apply $A/t5.patch;; v6b_t5) git -C $d apply $A/v6b.patch; git -C $d apply $A/t5.patch;; esac
  python3 $R/research/explorations/stage-counters-i9/harness/patch.py $d >/dev/null
  python3 $R/research/explorations/v6-in-context/i9/stage_patch.py $d >/dev/null
  (cd $d && CARGO_TARGET_DIR=$S/vmst-target-$a cargo build -q --release --features stage-counters --example stage_counters)
done
out=$S/stage-wall-base-v6b-t5-v6bt5.jsonl; : > $out
arms=(base v6b t5 v6b_t5)
for r in 0 1 2 3 4 5 6 7; do
  for j in 0 1 2 3; do
    a=${arms[$(((j + r) % 4))]}
    taskset -c 2 $S/vmst-target-$a/release/examples/stage_counters --mode 1t --file $R/corpora/wikidata.bz2 --reps 1 \
      | python3 -c "import json,sys; [print(json.dumps(dict(json.loads(l), arm='$a', round=$r))) for l in sys.stdin if l.strip()]" >> $out
  done
done
echo done
