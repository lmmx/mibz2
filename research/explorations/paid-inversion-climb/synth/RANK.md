# Climb ranking (checkpoint 5)

Tasks done 25 of 120; search effort: inventors 25, checkers 11, feed polls 10 (search effort is never charged to the decoder).
Savings are charged decoder CPU in x1 ms (bar 10.58), from counts and measured prices; none is a measured wall time. Native implementation and timing stay held until the blind calibration in ../synth/CAL passes.

## Shortlist (realistic saving >= bar, reproduced, semantics checked or proved)

(none yet)

## Survivors (charged ceiling >= bar), best first

| id | mechanism | signature | ceiling ms x1 | est saving ms x1 | p | novelty | next action | file |
|---|---|---|---:|---:|---:|---|---|---|
| c30 | S1 CSP: class-split page spelling. A test-free slot pass with true adv... | ClassTape + ClassDict -> Output (new typ... | 15.15 | 7.7 | 0.07 | new-representation | Native lane, cheapest kill/raise step: in the existing lv_pmu harness (research/exploratio... | research/explorations/paid-inversion-climb/synth/INV1/spelling.md |

## Below the bar (kept for composition, not refined)

- c9 Pre-paired literals on the exact-chain fold, one shared two-order walk: ceiling 10.4, est 2.6 (research/explorations/paid-inversion-climb/synth/INV1/bands.md)
- c6 One-YMM recency head: vperm2i128 + 2 vpshufb + vpor on lane-regrouped STEPS rows, one-regi...: ceiling 3.81, est 1.5 (research/explorations/paid-inversion-climb/synth/INV1/mtf.md)
- c25 S2: the shipped single-pass loop over the ClassTape representation (pre-scaled signed code...: ceiling 3, est 1.2 (research/explorations/paid-inversion-climb/synth/INV1/spelling.md)

## Pruned (26)

- c1 STOP for Syms -> Runs: AVX2 slot floor caps any exact MTF/RLE2 body at 8.53 ms x...: inventor STOP: Every exact body for Syms -> Runs on the AVX2 i9 has a charged ceiling of at most 8.53 ms x1, below the 10.58 bar, even with free bitmaps, a trimmed walk and mispredicts granted. The bi... (research/explorations/paid-inversion-climb/synth/INV1/mtf.md)
- c2 STOP: two-loop joint-front levers on #3940 (LUT shape, handoff, MTF list, carrie...: inventor STOP: Every two-loop lever's free-oracle ceiling is below the 10.58 bar: the largest is MTF moves free at 10.35, and that oracle is unattainable by rigidity. The one oracle over the bar, ever... (research/explorations/paid-inversion-climb/synth/INV1/front-joint.md)
- c3 STOP for single bodies of RawRuns -> Syms at the 10.58 ms bar (family-by-family ...: inventor STOP: No single body of the cell has a charged ceiling above 2.7 ms x1, against a 10.58 bar. The realistic composition of all eight families is about 4.4 ms. Only an all-oracle composition (a... (research/explorations/paid-inversion-climb/synth/INV1/huffman.md)
- c4 Built-table cache keyed on the code-length vector: phantom winner on x4 (calibra...: inventor STOP: The saving is zero on every distinct corpus. It appears only on x4, because x4 is four copies of x1, which makes it a phantom winner of the #4010 kind. It is recorded so later inventors... (research/explorations/paid-inversion-climb/synth/INV1/huffman.md)
- c5 No single body in the induction cell clears the bar at corrected prices: inventor STOP: Every mechanism class in the cell is below 10.58 ms x1 on its own at corrected prices, by arithmetic for steps and mispredicts and by measured records for instructions and arena. The re... (research/explorations/paid-inversion-climb/synth/INV1/induction.md)
- c7 Sparse magic scan completed by end-of-block chaining (SparseStarts): refuted: The segment claim fails on the real block lists. On x4, 7 of 181 64 KiB windows contain no block start, because one block covers the whole window (blocks reach 109 KB). That gives a segment o... (research/explorations/paid-inversion-climb/synth/INV1/huffman.md)
- c8 Co-issued decode and queue: the Huffman batch and #3940's literal step in one in...: refuted: A block containing symbol 256 (nInUse 256, alphaSize 258; synthetic block in fj1_check.py section C). Huffman stages 256 as 0 in the 1 KiB chunk, and SymBuf.bytes stores 255 plus a pos256 ent... (research/explorations/paid-inversion-climb/synth/INV1/front-joint.md)
- c10 Pre-paired literal nodes: each literal run built as a terminal-only, already-fin...: checker STOP: The exactness claim stands but the body still fails the bar. Counts and arithmetic reproduce exactly with independent code: x1 lit 13,534, steps 84,488->70,954, puts, final and bands ide... (research/explorations/paid-inversion-climb/synth/INV1/bands.md)
- c11 Dst-order line-complete wiring from DBands (bands in bottom order): inventor STOP: Binding SHARE. Links = Q o D^-1 is a permutation at band granularity, so one side is random. Dst order moves the random side onto 1.37 L2-missing queue lines a band, which costs about w... (research/explorations/paid-inversion-climb/synth/INV1/wiring.md)
- c12 PES-W: predicated elimination step over register tail windows: refuted: Smallest (exhaustive suite): L=(1,0,0), p=0, LIMIT=1, strips [[1,0,2,0]]. Step 2 is eq with x=1 == prev(y=3,1); cached head (2,524288) vs memory (1,1048832). Shipped bands [(1,[0,0])]; PES-W ... (research/explorations/paid-inversion-climb/synth/INV1/induction.md)
- c13 STOP for cross-block reuse: no content-keyed body is worth more than 4.94 ms x1 ...: inventor STOP: Bzip2 blocks are independent BWT instances, so only content-keyed work can be reused across them, and all of it is small at the measured prices. The largest body, XB-SLP on BM8, can sav... (research/explorations/paid-inversion-climb/synth/INV1/cross-block.md)
- c14 STOP (duplicate): another climb instance, w, already covers the cell-composition...: inventor STOP: A principal redirect assigns this cell to climb instance w, which has completed it. Inventing here would produce a duplicate rather than a distinct inventor. The redirect only narrows t... (research/explorations/paid-inversion-climb/synth/INV1/composition.md)
- c15 STOP (duplicate): another climb instance, w, already covers the cell-distinct qu...: inventor STOP: The principal's redirect (f10c0d257a) gives the distinct cell to instance w, which has completed it and is checking it. A second instance-a inventor would duplicate an owned cell, so th... (research/explorations/paid-inversion-climb/synth/INV1/distinct.md)
- c16 STOP (duplicate): climb instance w already covers the algebra cell (alg-five-fam...: inventor STOP: Principal redirect: INV1/algebra.md (f10c0d257a) assigns the algebra cell to climb instance w. w's alg-five-families-stop builds and charges every direction this cell names. Its largest... (research/explorations/paid-inversion-climb/synth/INV1/algebra.md)
- c17 Links tail aliased over the dead Syms + Runs scratch (AliasedLinks): refuted: Any Program-route block (n >= 65,536) that try_program refuses after wiring, with Runs where wiring writes. At X = 256 KiB, Runs sit at X + nsym < 4m on all 16 captures. Examples:
- the test ... (research/explorations/paid-inversion-climb/synth/INV1/wiring.md)
- c18 STOP (duplicate): climb instance w already covers the cell-format question; its ...: inventor STOP: The principal redirect gives this cell to instance w, which completed it as a STOP; both its sub-bar pieces are checked STOPs. The independent re-verification confirms the STOP. w's wit... (research/explorations/paid-inversion-climb/synth/INV1/format.md)
- c19 STOP (duplicate): climb instance b already covers the seed pick seed-words-chain...: inventor STOP: The principal's redirect (f10c0d257a) assigns this seed pick to climb instance b, and that file tells an instance-a inventor to return exactly this STOP. Instance b's record is complete... (research/explorations/paid-inversion-climb/synth/C/seed-words-chainfold-nodebuild.md)
- c20 STOP (duplicate): climb instance b already covers the seed pick seed-sys-output-...: inventor STOP: The redirect file names this exact outcome: one STOP candidate with key seed-sys-output-l3-evict-covered-by-b and the redirect path as witness. b's record is complete and checked. The b... (research/explorations/paid-inversion-climb/synth/C/seed-sys-output-l3-evict.md)
- c21 STOP (duplicate): climb instance b already covers the seed pick seed-words-chain...: inventor STOP: The principal's redirect (f10c0d257a) wrote this file as a stub that tells an instance-a inventor to return exactly this STOP. I checked the claim rather than trusting it. Instance b pr... (research/explorations/paid-inversion-climb/synth/C/seed-words-chainfold-pairedgap.md)
- c22 STOP for the identifier sector: no exact single body makes identifier visits che...: inventor STOP: Every direction's ceiling, with every cost at its floor, is below 10.58 on x1. The maximum is 9.39, and only as an unreachable relaxation (perfect pairing with free selection, which Lea... (research/explorations/paid-inversion-climb/synth/INV1/identifiers.md)
- c23 The (L,F) pair decision moved into Pass 1 via a ThinBits bit-field read per thin...: inventor STOP: The ceiling with classification at the 4-wide floor is 0.58 ms x1 (5.11 even with free classification), far below 10.58. The realistic saving is -5.8 ms x1 (-7.9 held-out). Moving the d... (research/explorations/paid-inversion-climb/synth/INV1/identifiers.md)
- c24 RankCert16: window-certified 16-entry MTF head (one XMM shuffle, no far check, i...: inventor STOP: The standalone ceiling is 1.95 ms x1 (2.27 held-out) and the realistic saving 1.11 (1.27 held-out), well below 10.58. Even on top of c1's generous floor body the total is 9.17 (10.25 wi... (research/explorations/paid-inversion-climb/synth/INV1/identifiers.md)
- c26 STOP (duplicate): climb instance b already covers the seed pick seed-dyn-rope-el...: inventor STOP: The principal redirect (f10c0d257a) gives this seed pick to climb instance b. b built, priced and checked it: b2 is a STOP (best rope body V3, ceiling 5.49, est -3.24 x1) and b12 is a c... (research/explorations/paid-inversion-climb/synth/C/seed-dyn-rope-elim-fused-sealwire.md)
- c27 STOP (duplicate, bound verified): the exact-chain strip fold as a separate branc...: inventor STOP: x1 gross saving, realistic / ceiling: 9.37 / 12.25 (arena 3.09/3.62, eliminate 4.34/5.03 at the corrected BM8 22.4/24.6 ns a step, seal 1.24/1.75, wire 0.70/1.63 at the measured 3.75 ns... (research/explorations/paid-inversion-climb/synth/C/seed-words-chainfold-merge-pass.md)
- c28 STOP (duplicate): climb instance b already covers the seed pick seed-sys-chase-h...: inventor STOP: Principal redirect f10c0d257a gives this seed to instance b, which built, priced and checked every placement. b4: inventor STOP, ceiling 7.8 < 10.58 even in a window model that is 2.3-3... (research/explorations/paid-inversion-climb/synth/C/seed-sys-chase-huff-coschedule.md)
- c29 STOP (duplicate, bound verified): climb instance b already covers the seed pick ...: inventor STOP: Duplicate under the principal redirect f10c0d257a. Instance b covers this pick completely and an independent checker has confirmed it, and instance a reproduced the binding numbers byte... (research/explorations/paid-inversion-climb/synth/C/seed-words-rankcut-level-composition.md)

## Queue

- seed-dyn-class-string-matching-prune (seed, priority 0.50)
- seed-dyn-census-floor-order (seed, priority 0.50)
- seed-dyn-rope-elim-materialize-arena (seed, priority 0.51)
- seed-dyn-links-tour-chase-prunes (seed, priority 0.50)
- seed-dyn-bands-tour-chase-prunes (seed, priority 0.50)
- seed-words-chainfold-strips-bands (seed, priority 0.51)
- seed-words-aa-interval-fused-sealwire (seed, priority 0.51)
- seed-sys-chase-mtf-coschedule (seed, priority 0.51)
- seed-sys-copy-phrase-spell (seed, priority 0.51)

Resume: rebuild args.state from pool.jsonl (one JSON object per candidate) and queue.json, then relaunch synth/workflow/pic-climb.js. Replay a candidate: read its file and check file; rerun its witness command from /home/user/mibz2.
