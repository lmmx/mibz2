claim: decoder-composition--fallback-forward-table-cost
by: antigravity
outcome: partial
evidence: branch research/fallback-forward-table-cost; research/composition-probes/fallback-forward-table-cost/README.md; PRESSURE.md; results/ (panel.tsv, stage-bench.txt, retention-fixed.txt, errors.txt, l3-sim.txt, phase-dissection.txt)

# Front-fed, shared-arena forward table (`cand1`) cuts fallback CPU, build cost, and mixed-stream retention

Separated fallback cost on the i9 receipts (`stream-pool-gate-i9`, `stream-placement-i9`) and via exact 20 MiB 16-way L3 simulation (`TT` 3.43 MiB/worker crosses L3 at 6 workers: 3.5% → 16.8% → 27.2% → 41.7% miss at 6/7/8/10 workers, matching the i9 `api` CPU knee 340 → 430 → 510 → 740 ms; Forward 1.92 MiB/worker stays at 0.00% table-only miss through 10 workers). Phase dissection of PR #4037 `strip` showed `scatter` (12.05 ms) is already faster than `base` `fill` (13.83 ms); the redundant `hist` pass (7.59 ms, 32% of `C`) dominates the deficit.

Built two candidates on `a60552acc` (0.5.38) sharing `Segmented::tt` (`tt.0: Vec<u32>`) + `try_reserve_exact` on fallback (mixed-stream peak link **`3,683,148 B`**, +2.3% over stock `3,599,832 B`, −38.4% vs PR #4037's `5,979,982 B`; caught and fixed a `Vec::reserve` doubling from 2.30 MB to 4.60 MB) + sparse `tag` clearing:
- **`cand1` (`front-hist-strip-shared`)**: moves `tile_hist` into `runs::front_avx2_u8`. Beats `base` end-to-end on `F + C + E` (50 blocks each): `text-fresh` `0.915×` (177.54 vs 193.95 ms), `enwiki-fresh` `0.955×` (161.00 vs 168.64 ms), `pattern` `0.696×` (17.40 vs 25.00 ms).
- **`cand2` (`strip-shared-no-front`)**: zero `src/runs.rs` changes, internal `u32` histogram. Ties `base` on `text-fresh` `F + C + E` (`194.08 ms`) and is slower on `enwiki-fresh` (`183.00 ms`).

264-process paired VM screen (directional only, strictly non-overlapping `text-fresh` and `enwiki-fresh` disjoint from all 49 prior windows; `enwiki-fresh` is a secondary target):
- `text-fresh w10`: `cand1` wall `0.918 [0.766, 1.100]`, CPU `0.912 [0.764, 1.088]`, RSS `0.762 [0.736, 0.789]`, faults −22.7%.
- `enwiki-fresh w10`: `cand1` wall `0.878 [0.826, 0.933]`, CPU `0.884 [0.847, 0.923]`, RSS `0.790 [0.780, 0.800]`, faults −20.2%.
- `pattern w10`: `cand1` wall `0.641 [0.535, 0.768]`, CPU `0.546 [0.453, 0.658]`, RSS `0.605 [0.559, 0.654]`.
- `wikidata 10` (default planner): `cand1` wall `0.960 [0.878, 1.050]`, CPU `0.953 [0.875, 1.038]`, RSS `0.998 [0.975, 1.022]`.
- 56 valid/damaged inputs × `serial`/`par4` (112 transcripts): byte-identical error transcripts (`aa0677ac...`).

Next action: independent B5 review of the two changed `unsafe` blocks (`words_mut` and `front_avx2_u8`'s `tile_hist` pointer), then queue the exploratory i9 registration in `PRESSURE.md` (distinct from PR #4077). No i9 queued or signalled, no production merge.

incidents: none
