# Ledger (append-only)

One line per decision: round, mechanism id, stage reached, verdict, the number that decided it, and
where its record is. Rejected candidates keep only the minimum reproducible evidence.

| when (UTC) | round | id | stage | verdict | deciding number | record |
|---|---|---|---|---|---|---|
| 2026-12-24 15:20 | F | captures | foundation | built | 16 blocks; x1 counts exact vs production | [captures/](captures/) |
| 2026-12-24T16:24Z | R01 | W00 | seed panel | complete | 3 lenses, 16 picks, every pick p <= 0.05; v1 wave loop stopped after the seeds and superseded by the asynchronous climb (wf_d53eccb1-306), whose feed watcher ingests W00 | synth/W00/ |
| seed-triage | R01 | seed-dyn-class-string-matching-prune | pruned | lb 77.05 (one stable counting-sort scatter over m rows) above every construction budget | synth/W00/ |
| seed-triage | R01 | seed-dyn-census-floor-order | pruned | est 50.3 > 42.67 and elimination schedules belong to the live card elim-order-expensive-steps (respected) | synth/W00/ |
| seed-triage | R01 | seed-dyn-links-tour-chase-prunes | pruned | corrected Links->Tour budget about 18.6 is under the hop floor m x 0.98 ns = 26.04: no chase body while m is unchanged | synth/W00/ |
| seed-triage | R01 | seed-dyn-bands-tour-chase-prunes | pruned | lb 53.14 and 48.33 above budget 45.38 | synth/W00/ |
| seed-triage | R01 | seed-words-aa-interval-fused-sealwire | sub-bar | realised saving about 7.6 < bar 10.58; kept for composition | synth/W00/ |
| climb | R01 | c1 | cell-mtf | pruned | ceiling 8.53 est 3.7 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/mtf.md |
| climb | R01 | c2 | cell-front-joint | pruned | ceiling 11.05 est 3 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/front-joint.md |
| climb | R01 | c3 | cell-huffman | pruned | ceiling 2.7 est 1.5 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/huffman.md |
| climb | R01 | c4 | cell-huffman | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/huffman.md |
| climb | R01 | c5 | cell-induction | pruned | ceiling 8.69 est 3.5 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/induction.md |
| climb | R01 | c6 | cell-mtf | sub-bar | ceiling 3.81 est 1.5 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/mtf.md |
| climb | R01 | c7 | cell-huffman | pruned | ceiling 2.57 est -0.15 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/huffman.md |
| climb | R01 | c8 | cell-front-joint | pruned | ceiling 11.1 est 0.7 p 0.01 | research/explorations/paid-inversion-climb/synth/INV1/front-joint.md |
| climb | R01 | c9 | cell-bands | sub-bar | ceiling 10.4 est 2.6 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/bands.md |
| climb | R01 | c10 | cell-bands | pruned | ceiling 2.96 est -1.39 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/bands.md |
| 2026-12-24T18:15Z | R01 | CAL | blind calibration (rule 8) | PASS at the checked stage; single pricer fails bookkeeping (0.41x) | C1 rejected (book 55.6/52.5 vs 71.7), C2 kept (saving ~21.0; realised ~14.1 x4, 0.67x), C3 rejected; native lane open for checked shortlist | synth/CAL/VERDICT.md |
| climb | R01 | c11 | cell-wiring | pruned | ceiling 4.41 est -5.61 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/wiring.md |
| climb | R01 | c12 | cell-induction | pruned | ceiling 0.24 est -1.53 p 0.01 | research/explorations/paid-inversion-climb/synth/INV1/induction.md |
| climb | R01 | c13 | cell-cross-block | pruned | ceiling 4.94 est 0.45 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/cross-block.md |
| climb | R01 | c14 | cell-composition | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/composition.md |
| climb | R01 | c15 | cell-distinct | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/distinct.md |
| climb-b | R01 | b1 | seed-sys-output-l3-evict | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-sys-output-l3-evict.md |
| climb-b | R01 | b2 | seed-dyn-rope-elim-fused-sealwire | pruned | ceiling 5.49 est -3.24 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-dyn-rope-elim-fused-sealwire.md |
| climb-b | R01 | b3 | seed-words-chainfold-nodebuild | pruned | ceiling 13.05 est 5.65 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-words-chainfold-nodebuild.md |
| climb-b | R01 | b4 | seed-sys-chase-huff-coschedule | pruned | ceiling 7.8 est 0.7 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-sys-chase-huff-coschedule.md |
| climb-b | R01 | b5 | seed-sys-chase-huff-coschedule | pruned | ceiling -6.8 est -11.3 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-sys-chase-huff-coschedule.md |
| climb-b | R01 | b6 | seed-words-rankcut-level-composition | pruned | ceiling 25.2 est -16.5 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-words-rankcut-level-composition.md |
| climb-b | R01 | b7 | seed-words-rankcut-level-composition | pruned | ceiling 34.6 est -2.5 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-words-rankcut-level-composition.md |
| climb-b | R01 | b8 | seed-sys-output-l3-evict | pruned | ceiling 17.24 est -1.86 p 0.06 | research/explorations/paid-inversion-climb/synth/C/b-seed-sys-output-l3-evict.md |
| climb-b | R01 | b9 | seed-words-rankcut-level-composition | pruned | ceiling 27.26 est -1.38 p 0.03 | research/explorations/paid-inversion-climb/synth/C/b-seed-words-rankcut-level-composition.md |
| climb-b | R01 | b10 | seed-sys-chase-huff-coschedule | pruned | ceiling 3 est -0.7 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-sys-chase-huff-coschedule.md |
| climb-b | R01 | b11 | seed-words-chainfold-nodebuild | pruned | ceiling 10.64 est 4.18 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-words-chainfold-nodebuild.md |
| climb-b | R01 | b12 | seed-dyn-rope-elim-fused-sealwire | pruned | ceiling 5.19 est -2.45 p 0.00 | research/explorations/paid-inversion-climb/synth/C/b-seed-dyn-rope-elim-fused-sealwire.md |
| climb-w | R01 | w1 | feed-w-distinct | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-distinct.md |
| climb-w | R01 | w2 | feed-w-format | pruned | ceiling 8.28 est 3 p 0.00 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-format.md |
| climb-w | R01 | w3 | feed-w-composition | pruned | ceiling 176 est 39.9 p 0.00 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-composition.md |
| climb-w | R01 | w4 | feed-w-algebra | pruned | ceiling 7.16 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-algebra.md |
| climb-w | R01 | w5 | feed-w-distinct | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-distinct.md |
| climb-w | R01 | w6 | feed-w-format | pruned | ceiling 3.2 est 1 p 0.00 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-format.md |
| climb-w | R01 | w7 | feed-w-format | pruned | ceiling 1.25 est 0.9 p 0.00 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-format.md |
| climb-w | R01 | w8 | feed-w-composition | pruned | ceiling 45.2 est 5.67 p 0.01 | research/explorations/paid-inversion-climb/synth/C/w-feed-w-composition.md |
| 2026-12-24T19:00Z | principal | route STOP (10 GB/s unreachable on 10t_direct, fresh, ten workers) verified by three lenses: **stands**; corrections (#3940 realisation 1.16-1.29x on the call, c robust ~0.88, held-out call x1.65 a byte, output-page first touch ~55.0) broadcast to vocab/prices.md; owner levers (reuse lane; page size; SMT first-touch helpers) recorded as pending decisions | synth/C/w-route-stop--verify-{accounting,mechanisms,factor-heldout}.md |
| climb | R01 | c16 | cell-algebra | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/algebra.md |
| climb | R01 | c17 | cell-wiring | pruned | ceiling 6.34 est 2.15 p 0.02 | research/explorations/paid-inversion-climb/synth/INV1/wiring.md |
| climb | R01 | c18 | cell-format | pruned | ceiling 9.4 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/format.md |
| climb | R01 | c19 | seed-words-chainfold-nodebuild | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/C/seed-words-chainfold-nodebuild.md |
| climb | R01 | c20 | seed-sys-output-l3-evict | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/C/seed-sys-output-l3-evict.md |
| climb | R01 | c21 | seed-words-chainfold-pairedgap | pruned | ceiling 0 est 0 p 0.00 | research/explorations/paid-inversion-climb/synth/C/seed-words-chainfold-pairedgap.md |
| climb | R01 | c22 | cell-identifiers | pruned | ceiling 9.39 est 0.1 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/identifiers.md |
| climb | R01 | c23 | cell-identifiers | pruned | ceiling 0.58 est -5.8 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/identifiers.md |
| climb | R01 | c24 | cell-identifiers | pruned | ceiling 1.95 est 1.11 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/identifiers.md |
| climb | R01 | c25 | cell-spelling | sub-bar | ceiling 3 est 1.2 p 0.00 | research/explorations/paid-inversion-climb/synth/INV1/spelling.md |
| climb | R01 | c26 | seed-dyn-rope-elim-fused-sealwire | pruned | ceiling 9.11 est -3.24 p 0.00 | research/explorations/paid-inversion-climb/synth/C/seed-dyn-rope-elim-fused-sealwire.md |
| climb | R01 | c27 | seed-words-chainfold-merge-pass | pruned | ceiling 10.42 est 5.42 p 0.00 | research/explorations/paid-inversion-climb/synth/C/seed-words-chainfold-merge-pass.md |
| climb | R01 | c28 | seed-sys-chase-huff-coschedule | pruned | ceiling 7.82 est 0.7 p 0.00 | research/explorations/paid-inversion-climb/synth/C/seed-sys-chase-huff-coschedule.md |
| climb | R01 | c29 | seed-words-rankcut-level-composition | pruned | ceiling 27.26 est -1.38 p 0.00 | research/explorations/paid-inversion-climb/synth/C/seed-words-rankcut-level-composition.md |
| climb | R01 | c30 | cell-spelling | survivor | ceiling 15.15 est 7.7 p 0.07 | research/explorations/paid-inversion-climb/synth/INV1/spelling.md |
| 2026-12-24T19:25Z | principal | owner instruction to conclude: round 2 cancelled at launch, instances b and a stopped (a after its two decisive checks returned); class-split page spelling check **marginal** (exact on independent replay; omitted obligation: mask ANDed with the processed prefix; checked 15.15 / 7.7 after the coupling tax, 1.3x bookkeeping margin and the measured 5.65-cycle pass-2 stall); role-affine job order check **STOP** (credit base 19.13 CPI-type, not 25.96; ceiling 9.36, realistic 5.0); ClaimDead CD1/CD2 checks rerun in wf_13c7ffa0-106 (route-bearing traffic form) | synth/INV1/spelling--1--check.md, synth/INV1/output-memory--1--check.md, synth/C/feed-feed-scratch-residency.md |
| 2026-12-24T19:50Z | principal | ClaimDead checks: CD1 claim-dead-wx **STOP** (9.06 / 1.54), CD2 claim-dead-all **STOP** (12.58 / -1.4); route-level STOP unchanged (CD2 could lower only the E2 traffic floor, to 82.0 ms at its corrected ceiling, and rests on the unmeasured user-mode no-RFO premise: handoff H1) | synth/C/feed-feed-scratch-residency--{1,2}--check.md |
| 2026-12-24T20:55Z | principal | native lane: class-split page spelling built exact (d0e250d140), review passed (033709d62c), screen **STOP** (dc7da2cb81): x1 0.9717 / 0.9847, held-out 0.9719 / 0.9794 against <= 0.845-0.916; projected 1.0-3.6 ms x1 | native/csp/SCREEN.md |
