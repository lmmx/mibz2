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
| R1 | oracle-price-list | rounds/R1/oracle-price-list.md | completed + checked | CONDITIONAL narrowed: parse-acquisition allowance 133.7 ms pf (8.83 ns/run); for 10 GB/s 72.0 ms (4.76 ns/run); direct out of reach even with a free parse | file Replay |
| R1 | cylinder-copies | rounds/R1/cylinder-copies.md | completed + checked | STOP sound (107.9 ms); real obstruction is source discovery/registration | file Replay |
| R1 | compressed-permutation-ops | rounds/R1/compressed-permutation-ops.md | completed + checked | IMPOSSIBILITY confirmed in scope (116.31 ms) | file Replay |
| R1 | literal-streaks; cut-orbit-copy-lengths | rounds/R1/*.md | completed + checked | literal-streaks STOP (parked by price); cut-orbit-copy-lengths STOP confirmed | file Replay |
| R1 | phrase-end-ranks; group-motion-lcp | rounds/R1/*.md | completed (+ phrase-end check) | phrase-end-ranks IMPOSSIBILITY scoped (forced selects 17.4 > 11.07 for 10 GB/s; check: STOP sound, direct-mode exclusion weak); group-motion-lcp CONDITIONAL V5-D direct only under A1 (check running) | file Replay |
| R2 | cut-orbit-bands | rounds/R2/cut-orbit-bands.md | completed, check running | CONDITIONAL: exact backward tower (9.77M pieces, 6.04M events), Tier B 33.86 vs 39.79 only under A1-A4; P9 realisation evidence weighs against A1/A4 | file Replay |
| R2 | identifier-core | rounds/R2/identifier-core.md | completed | STOP (class decomposition; D2 two-phase nets -6.42 opt / +9.59 meas vs -8.05 bar; ceiling <= 15.9-22.8 ms) | file Replay |
| R2 | settle-algebra | rounds/R2/settle-algebra.md | completed + checked | check: exactness confirmed (LAM >= 15), two uncharged items -> STOP on par_fused | checks/settle-algebra.md |
| R2 | streaming-induction | rounds/R2/streaming-induction.md | completed + checked | STOP (route); IMPOSSIBILITY for Open's own elimination order; fusion removes <= arena pass 8.88 | file Replay |
| R2 | lex-phrase-starts | rounds/R2/lex-phrase-starts.md | running | - | wf_67d523ed-81e |
| R3 | forward-band-sim (P8 formalised + variants), pass1-without-arena, adaptive-retained-set, post-p8-residual | rounds/R3/*.md | completed; checks: pass1 STOP confirmed, adaptive-R STOP sound (price-hinged), post-p8-residual exactness+counts CONFIRMED but PROMISING NOT SUSTAINED (STOP scalar, SIMD break-even <= ~1 bar; agrees with native P10); forward-band-sim check running | prefix reuse: native P10; others file Replay | wf_53b7efce-388 |
| R4 | construction-lower-bound, offset-rule-visits, lyndon-thin-predictor, simd-realisation, word-dag, feasibility-envelope | rounds/R4/*.md | feasibility-envelope FINAL (check running); others running | envelope: CONDITIONAL (scoped) + IMPOSSIBILITY sub-results at the 119.16 cap: plain traversal (<=0.502 ns/step needed), induction-derived grammars, Open event shape on direct, copies in Open frame and every decoder-realisable copy-constructor class; NOT excluded: F1 Open events at <=1.1406x i9 floors (today 1.809), F2 copy parse from runs <=85.07 ms all-in (5.62 ns/run; no constructor), F3 within F2 | wf_ee2d5776-86d |
| R5 | qfree-consumer (inverse-G wiring / Q-free chase), two-coordinate-induction (G,Q), parse-vs-ranks, i9-residency-repricing, band-record-floor | rounds/R5/*.md | running | - | wf_eac867c2-b87 |
| P | P1-P3 Open breakdown, row-space copy bound (r-bounded), v ~ z | principal/notes.md | completed | bounds (read-only analysis) | notes |
| P | P4 W2-a rule-only LIMIT knee | principal/notes.md | completed | REJECTED at cost bound (LIMIT 4 +5.7 ms, LIMIT 2 +31 ms at Rauzy prices) | notes |
| P | P5 locality duality; P6 identifier floor | principal/notes.md | completed | bounds: copy prize <= ~25 ms net (>= 64 B phrases); identifier floor constant-factor | notes |
| P | P7 twins v2 (per-run co-travel bookkeeping) | principal/notes.md | completed | REJECTED at cost bound (net <= -1.4 ms) | notes |
| P | P8 forward band simulation (no arena / Rauzy / seal) | principal/notes.md, principal/screens/ | completed: cost-bound SURVIVOR, native body STOP (P9) | bands = Open's sealed bands (0-7/block); steps 0.553 m; CONDITIONAL saving 15.9-20.1 ms pf | `python3 principal/screens/band_sim.py 16 47 120 194 305 359 367`; `python3 principal/screens/scan_len.py 47 359 120` |
| lane | P8 fsim (native) | **STOP (body, VM-rejected)**: exact 233/233 + CRC; best B 1.35-1.8x Open arena+elim+seal, floor also above | principal/notes.md P9 | `cd harness && CARGO_TARGET_DIR=$PWD/target cargo build --release --bin lane && BLOCK_COSTS=../../cost-map/results/block-costs.tsv ./target/release/lane check ../../../corpora/wikidata.bz2 ms8 && ./target/release/lane stage ../../../corpora/wikidata.bz2 3 8 idx` |
| lane | P8 balanced move structure + AVX2 floor | exact (bal1 233/233 + CRC; SIMD sums equal scalar); floor 2.82-2.88 ns/lookup = 34 ms x1 vs Open arena+elim+seal ~48-70 ms VM; full P8-SIMD est. 50-65 ms: break-even to ~1 bar, parked CONDITIONAL | principal/notes.md P9.3 | `FLOOR_SIMD=1 ./target/release/lane stage CORPUS 4 8 bal` (BLOCK_COSTS set) |
| lane | P10 row-order prefix reuse (R3) | exact 233/233+CRC (pr, prbal, prb, prk4/8); own lookups 4,961,365 = 0.411 of P8 (count confirmed); best scalar prb B/C0 0.595-0.600, all-in ~1.32-1.40x Open replaced: STOP scalar body; SIMD est. break-even, parked CONDITIONAL | principal/notes.md P10 | `./target/release/lane stage CORPUS 4 1 prb` (BLOCK_COSTS set) |

Note: records are cut at 127 rows (src/runs.rs CAP = 127), not 255 as BRIEF.md s1 first said; thin/thick is
decided on the maximal run width (take_thick merges continuations), so counts above are unaffected.
