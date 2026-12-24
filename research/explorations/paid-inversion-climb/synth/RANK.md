# Climb ranking (checkpoint 3)

Tasks done 17 of 120; search effort: inventors 17, checkers 11, feed polls 9 (search effort is never charged to the decoder).
Savings are charged decoder CPU in x1 ms (bar 10.58), from counts and measured prices; none is a measured wall time. Native implementation and timing stay held until the blind calibration in ../synth/CAL passes.

## Shortlist (realistic saving >= bar, reproduced, semantics checked or proved)

(none yet)

## Survivors (charged ceiling >= bar), best first

(none yet)

## Below the bar (kept for composition, not refined)

- c9 Pre-paired literals on the exact-chain fold, one shared two-order walk: ceiling 10.4, est 2.6 (research/explorations/paid-inversion-climb/synth/INV1/bands.md)
- c6 One-YMM recency head: vperm2i128 + 2 vpshufb + vpor on lane-regrouped STEPS rows, one-regi...: ceiling 3.81, est 1.5 (research/explorations/paid-inversion-climb/synth/INV1/mtf.md)

## Pruned (17)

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

## Queue

- seed-dyn-rope-elim-fused-sealwire (seed, priority 0.52)
- seed-dyn-rope-elim-materialize-strips (seed, priority 0.51)
- seed-dyn-class-string-matching-prune (seed, priority 0.50)
- seed-dyn-census-floor-order (seed, priority 0.50)
- seed-dyn-rope-elim-materialize-arena (seed, priority 0.51)
- seed-dyn-links-tour-chase-prunes (seed, priority 0.50)
- seed-dyn-bands-tour-chase-prunes (seed, priority 0.50)
- seed-words-chainfold-merge-pass (seed, priority 0.52)
- seed-words-chainfold-pairedgap (seed, priority 0.52)
- seed-words-rankcut-level-composition (seed, priority 0.52)
- seed-words-chainfold-strips-bands (seed, priority 0.51)
- seed-words-aa-interval-fused-sealwire (seed, priority 0.51)
- seed-sys-chase-huff-coschedule (seed, priority 0.52)
- seed-sys-wire-run-contract (seed, priority 0.52)
- seed-sys-chase-mtf-coschedule (seed, priority 0.51)
- seed-sys-copy-phrase-spell (seed, priority 0.51)

Resume: rebuild args.state from pool.jsonl (one JSON object per candidate) and queue.json, then relaunch synth/workflow/pic-climb.js. Replay a candidate: read its file and check file; rerun its witness command from /home/user/mibz2.
