claim: explore--bulk-operation-synthesis
by: bulk-operation-synthesis
outcome: done
evidence: research/explorations/bulk-operation-synthesis/REPORT.md, origin/master 18384ce961a92b50edfcad7837b09288fc2fa322, wikidata.bz2 sha256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915

Completed the one-session bulk-operation synthesis pilot targeting the `Pass 1 -> induction` boundary with wiring's thin-run ordering inputs preserved (`Closed` / `RunStream` / `RunStreamWithThinOrder`). All 233 Open Wikidata blocks reconcile with 0 residual against `research/cost-map/results/block-costs.tsv` and `i9-prices.json["counts_x1"]`. Prices are anchored strictly to `i9_direct` or matched structural VM ratios (`[DERIVED] vm_anchored`, `[0.3777, 0.5737]`, zero percentage discounts).

Key results:
- Bottom-up search (`results/search-results.json`): 76 verified target-matching candidates checked on 4,476 exhaustive small blocks (binary `n<=8`, ternary `n<=6`) + 20 stratified Wikidata Open blocks with zero counterexamples; 62 beat `REF_CLASSIC`, 34 beat `#3812`, 4 beat `REF_ATLAS_STACK_RETAINED` (all `fused_dom_compact` variants at `240.135-240.259 ms x4` vs `241.297 ms x4`).
- `FusionState` ablation: in the composable-stream language (no monolithic shortcuts, cap `550 ms x4`), `FS=ON` keeps `44 / 1 / 2` live and finds the single-traversal fused pipeline (`1` match), while `FS=OFF` keeps `39 / 1 / 1` and loses it (`0` matches).
- Loophole caught: an initial `build_arena_from_dom_img` price omitted 1.80M 16B `Narrow` node emits; fixed to `anchor_rank_nodes - prim_counting_sort_strips_rank` and locked in `test_synthesis.py`.
- 233-block `plan.py` promotion pricing (`alpha=0.1641`): **no new candidate clears >=3%** against `#3812` (`98.552 ms` D / `98.646 ms` J) or `atlas-stack` standalone / composed. Best candidate `fused_dom_compact` forecasts `98.451 ms` (`-0.10%`) D / `98.402 ms` (`-0.25%`) J vs `#3812` (sensitivity J: `98.718 ms`, `+0.07%`). Once `#3812` is parent, `rank_nodes_from_edges` totals only `5.39 ms x1` (~2.2% wall ceiling).
- Side finding: `src/open.rs:703` `out.resize(n + INLINE, 0)` accounts for ~`9.44 ms x1` (`37.75 ms x4`) at `pass1_out_zero_byte = 0.045 ns/B`, explaining the gap between loop-only `21.51 ms x1` and measured i9 Pass 1 `30.57 ms` D / `30.84 ms` J (1.2% / 0.3% residual).
- Exported laws: `exported-laws.txt` (`equations.txt` schema) and draft `exported-laws.lean` (`lean`/`lake` not installed on this VM; no candidate cleared 3% for formal promotion).
- No `src/` changes and no i9 recipe queued. Unit suite: `13/13 OK`.
