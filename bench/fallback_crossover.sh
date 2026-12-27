#!/usr/bin/env bash
# Re-test the fallback's crossover (src/bwt/forward/load.rs) inside a worker-count sweep
# (docs/RELEASING.md section 5c): the shipped one against a full block fewer, a full block more, and never
# using the forward table, unpinned, through both APIs.
#
#     bash bench/fallback_crossover.sh AB OUT_DIR TEXT.bz2 PATTERN.bz2 ROUNDS [validate]
#
# AB is the candidate's driver, built from this checkout's src; OUT_DIR holds the sweep's env.json. 8 rounds
# are 512 decodes, about 20 minutes on the i9. Writes fallback-*.jsonl and four
# fallback-*-verdict.txt there, which bench/release_chain.py reads with the sweep's others: any change
# of crossover, or a loss to never using the table, stops the release for its author to read.
set -euo pipefail
ab=$1 out=$2 text=$3 pattern=$4 rounds=$5 mode=${6:-}
here=$(dirname "${BASH_SOURCE[0]}")
# around the crossover, and at the thread count it is for
threads=3,4,6,10
block=900000
shipped=$(sed -n 's/^pub const CROSSOVER_ROWS: usize = \([0-9_]*\);$/\1/p' "$here/../src/bwt/forward/load.rs" | tr -d _)
[ -n "$shipped" ] || { echo "fallback_crossover: no CROSSOVER_ROWS in src/bwt/forward/load.rs"; exit 1; }
others=(crossover-never "crossover-$((shipped + block))")
# (at or under one block, a decode on one thread would take the table)
[ $((shipped - block)) -le $block ] || others+=("crossover-$((shipped - block))")
read -r cores cpus < <(lscpu -p=CORE | awk '!/^#/ { n++; if (!s[$1]++) c++ } END { print c, n }')
mapfile -t settle < <(python3 "$here/settle_policy.py" args --driver "$ab" --family unpinned --threads $threads)
for api in mibz2 mibz2-whole; do
  arms=$api cands=()
  for o in "${others[@]}"; do
    arms+=",$api+$o"
    cands+=(--cand "$api+$o" --judge-at "$api+$o=$threads")
  done
  if [ "$mode" = validate ]; then
    "$ab" validate --arms "$arms"
    continue
  fi
  rows=$out/fallback-$api.jsonl
  "$ab" run "$rows" --arms "$arms" --threads $threads --rounds "$rounds" "${settle[@]}" --unpinned "$text" "$pattern"
  for main in "$text" "$pattern"; do
    guard=$text
    [ "$main" = "$pattern" ] || guard=$pattern
    main=$(basename "$main" .bz2)
    # (four families: each API's gains on each corpus)
    python3 "$here/two_arm.py" "$rows" --ref "$api" "${cands[@]}" --main "$main" --guard "$(basename "$guard" .bz2)" \
      --judged $threads --controls "" --rounds "$rounds" --env "$out/env.json" --cores "$cores" --cpus "$cpus" \
      --alpha 0.0125 --hold-max-threads 0 --unpinned | tee "$out/fallback-$api-$main-verdict.txt" \
      || echo "fallback_crossover: $api on $main is VOID (its verdict file says why)"
  done
done
