claim: explore--literal-visit-cost (unheld branch-only empirical investigation; frontier.py claim timed out reconciling in-memory-reader-one-block-at-a-time)
by: antigravity
outcome: stop
branch: research/literal-visit-cost
draws_on: b95d013c8803a65014a7b84bb305a2fd3fc3c377:research/uc-intermediate/README.md, e1a43808c12b5fd9e3b2947037d727cb35fcbc10:research/explorations/compressed-front-end/README.md

Empirical anatomy of why 81.6% of Open visits (`x1`) account for only 10.3% of output bytes (`research/explorations/literal-visit-cost/README.md`):

- Verified SHA-256 captures: `x1` (117 train / 116 held), `distinct` (60 dev / 59 held), plus non-Wikidata `repo_text` (33 Open blocks) and synthetic `synth_uuid` (13 Open blocks).
- Two compounding causes: (1) numerator — `stmt_uuid` (100.0% unique v4 UUIDs, 127.6b empirical entropy) is 41.1% of `lit` (`x1` train; 36.3% held; 25.8%/26.8% `distinct`) and `sha1_40` is 8.2%/9.8% (`x1`; 18.3%/18.5% `distinct`). Together unique `stmt_uuid` (27.10M bits) + unique `sha1_40` (3.43M bits) are 32.2% of ALL compressed bits in `wikidata.bz2`. (2) denominator — `LIMIT=16` collapses repeated JSON boilerplate into 6.4% `LONG` visits carrying 81.8% of bytes (contrast `repo_text`: 77.9% `lit` = 51.2% of bytes).
- Sub-LIMIT repeated context (`lcp >= 16`, `mult 2..16`) is 43.1%/46.4% of `lit` (`x1` train/held, 35.3%/37.7% of `m`; `sha1_rep` is 100% `lcp >= 64`).
- Physical/instruction costs (`e1a43808` `cfl.tsv` + `objdump`): `run_out_u16_const_bits::<17,12>` is 5 insns / 5 slots (1.266x lane drain, 1.10 ns/hop MLP-bound over 435-791 KiB `links`, 0.02%/0.01% same-64B-line locality); `spell_inline_long_avx2` is 10 insns / 9 slots (2.98 cyc = 0.61 ns/lit). Marginal removable-lane cost is ~2.56 ns/lit (~55.5 ms x1 total vs ~18.3 ms x1 for `LONG`). `nonlit_links` fits <= 256 KiB L2 on 233/233 `x1` and 119/119 `distinct` blocks; `OutQ16` wastes 123-142 KiB/blk.
- Exhaustive small-input check of Retained Pigeonhole Literal-Sandwich Theorem caught an `n=16` thick-strip counterexample; corrected theorem (`same_literal_band` precondition) passed 3,064 blocks / 16,945 interior steps / 0 counterexamples. Full `x1` static `w>=3` interior ceiling is 5,984,879 rows (22.53% of `m`, 12.99 ms x1 at 2.17 ns/visit before any constructor/endpoint/bookkeeping cost) — below the 9.80 ms bar at >= 2.3 ns/interval.
- Verdict: STOP on advancing any new literal-visit deletion candidate. No i9 dispatch, heavy CI, or production merge.
