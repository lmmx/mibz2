# Round manifest

Source pins: master 9792490c; hole pricer branch claude/exciting-shannon-0vsbqx e7c6cb45; corpus
SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915; Rust 1.99.1; Lean 4.37.1.

| round | mechanism | file | state | verdict (scope) | replay |
|---|---|---|---|---|---|
| R0 | shared captures + loader | tools/blocks.py | completed | exact (n, r, m match cost map) | README.md |
| R1 | foundation map (open, stops, census-text, census-tour, literature, prices) | map/*.md | completed | shared input (checkpoint cb506876) | each part's Replay section |
| R1 | periodicity-cyclic | rounds/R1/periodicity-cyclic.md | completed + checked | Q1 gcd-reduction contract (mandatory, ~0.001 ms); Q2 self-copy STOP (ceiling 0.975 ms < 8.05 bar) | file Replay |
| R1 | visit-lower-bound | rounds/R1/visit-lower-bound.md | completed + checked | IMPOSSIBILITY scoped: D1 floor 13.85 pf; A1 >= 0.493 m visits; per-run local tour constructors >= 139.5 ms; stepping with bookkeeping dead. Check: offset rules a0/a1 and bookkeeping-free S_B stepping UNDECIDED; open window = non-tour non-walk phrase-rank constructor <= 9.6 ns pf | file Replay (+ VisitBounds.lean) |
| R1 | sadic-grammar | rounds/R1/sadic-grammar.md | completed + checked | STOP (Rauzy-Zorich SLPs on pi_R and psi; pir non-step work 94.6 > 90.61) | file Replay |
| R1 | orbit-ruling-sets | rounds/R1/orbit-ruling-sets.md | completed + checked | STOP (ceiling 42.21 < 69.74); lazy-claim complement CONDITIONAL <= 13.5 ms if <= 0.28 ns/walked step | file Replay |
| R1 | kempa-lz | rounds/R1/kempa-lz.md | completed + checked | STOP (best 236.6 pf vs 180.85); narrow open: L2-resident entropy-coded Psi^4 needs <= 1.76 ns/step | file Replay |
| R1 | lyndon-cycle-splitting | rounds/R1/lyndon-cycle-splitting.md | completed + checked | STOP for A, B, C-thick, E2; C-thin oracle-selected excision OPEN-CONDITIONAL 11-12 ms, needs a run-only predictor (~1% of thin runs) < 4 ns/thin run | file Replay |
| R1 | oracle-price-list | rounds/R1/oracle-price-list.md | completed, check running | CONDITIONAL (oracle prices; see file) | file Replay |
| R1 | cylinder-copies | rounds/R1/cylinder-copies.md | completed, check running | STOP (107.9 ms) | file Replay |
| R1 | compressed-permutation-ops | rounds/R1/compressed-permutation-ops.md | completed, check running | IMPOSSIBILITY (116.31 ms) | file Replay |
| R1 | literal-streaks, cut-orbit-copy-lengths, phrase-end-ranks, group-motion-lcp | rounds/R1/*.md | running | - | wf_e449f4f1-b7f |
| R2 | cut-orbit-bands, identifier-core, lex-phrase-starts, settle-algebra, streaming-induction | rounds/R2/*.md | running | - | wf_67d523ed-81e |
| R3 | forward-band-sim (P8 formalised + variants), pass1-without-arena, adaptive-retained-set, post-p8-residual | rounds/R3/*.md | running | - | wf_53b7efce-388 |
| P | P1-P3 Open breakdown, row-space copy bound (r-bounded), v ~ z | principal/notes.md | completed | bounds (read-only analysis) | notes |
| P | P4 W2-a rule-only LIMIT knee | principal/notes.md | completed | REJECTED at cost bound (LIMIT 4 +5.7 ms, LIMIT 2 +31 ms at Rauzy prices) | notes |
| P | P5 locality duality; P6 identifier floor | principal/notes.md | completed | bounds: copy prize <= ~25 ms net (>= 64 B phrases); identifier floor constant-factor | notes |
| P | P7 twins v2 (per-run co-travel bookkeeping) | principal/notes.md | completed | REJECTED at cost bound (net <= -1.4 ms) | notes |
| P | P8 forward band simulation (no arena / Rauzy / seal) | principal/notes.md, principal/screens/ | completed: cost-bound SURVIVOR, native body STOP (P9) | bands = Open's sealed bands (0-7/block); steps 0.553 m; CONDITIONAL saving 15.9-20.1 ms pf | `python3 principal/screens/band_sim.py 16 47 120 194 305 359 367`; `python3 principal/screens/scan_len.py 47 359 120` |
| lane | P8 fsim (native) | **STOP (body, VM-rejected)**: exact 233/233 + CRC; best B 1.35-1.8x Open arena+elim+seal, floor also above | principal/notes.md P9 | `cd harness && CARGO_TARGET_DIR=$PWD/target cargo build --release --bin lane && BLOCK_COSTS=../../cost-map/results/block-costs.tsv ./target/release/lane check ../../../corpora/wikidata.bz2 ms8 && ./target/release/lane stage ../../../corpora/wikidata.bz2 3 8 idx` |

Note: records are cut at 127 rows (src/runs.rs CAP = 127), not 255 as BRIEF.md s1 first said; thin/thick is
decided on the maximal run width (take_thick merges continuations), so counts above are unaffected.
