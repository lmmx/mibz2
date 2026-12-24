# Climb ranking (checkpoint 1)

Tasks done 9 of 120; search effort: inventors 9, checkers 6, feed polls 5 (search effort is never charged to the decoder).
Savings are charged decoder CPU in x1 ms (bar 10.58), from counts and measured prices; none is a measured wall time. Native implementation and timing stay held until the blind calibration in ../synth/CAL passes.

## Shortlist (realistic saving >= bar, reproduced, semantics checked or proved)

(none yet)

## Survivors (charged ceiling >= bar), best first

(none yet)

## Below the bar (kept for composition, not refined)

- c9 Pre-paired literals on the exact-chain fold, one shared two-order walk: ceiling 10.4, est 2.6 (research/explorations/paid-inversion-climb/synth/INV1/bands.md)
- c6 One-YMM recency head: vperm2i128 + 2 vpshufb + vpor on lane-regrouped STEPS rows, one-regi...: ceiling 3.81, est 1.5 (research/explorations/paid-inversion-climb/synth/INV1/mtf.md)

## Pruned (8)

- c1 STOP for Syms -> Runs: AVX2 slot floor caps any exact MTF/RLE2 body at 8.53 ms x...: inventor STOP: Every exact body for Syms -> Runs on the AVX2 i9 has a charged ceiling of at most 8.53 ms x1, below the 10.58 bar, even with free bitmaps, a trimmed walk and mispredicts granted. The bi... (research/explorations/paid-inversion-climb/synth/INV1/mtf.md)
- c2 STOP: two-loop joint-front levers on #3940 (LUT shape, handoff, MTF list, carrie...: inventor STOP: Every two-loop lever's free-oracle ceiling is below the 10.58 bar: the largest is MTF moves free at 10.35, and that oracle is unattainable by rigidity. The one oracle over the bar, ever... (research/explorations/paid-inversion-climb/synth/INV1/front-joint.md)
- c3 STOP for single bodies of RawRuns -> Syms at the 10.58 ms bar (family-by-family ...: inventor STOP: No single body of the cell has a charged ceiling above 2.7 ms x1, against a 10.58 bar. The realistic composition of all eight families is about 4.4 ms. Only an all-oracle composition (a... (research/explorations/paid-inversion-climb/synth/INV1/huffman.md)
- c4 Built-table cache keyed on the code-length vector: phantom winner on x4 (calibra...: inventor STOP: The saving is zero on every distinct corpus. It appears only on x4, because x4 is four copies of x1, which makes it a phantom winner of the #4010 kind. It is recorded so later inventors... (research/explorations/paid-inversion-climb/synth/INV1/huffman.md)
- c5 No single body in the induction cell clears the bar at corrected prices: inventor STOP: Every mechanism class in the cell is below 10.58 ms x1 on its own at corrected prices, by arithmetic for steps and mispredicts and by measured records for instructions and arena. The re... (research/explorations/paid-inversion-climb/synth/INV1/induction.md)
- c7 Sparse magic scan completed by end-of-block chaining (SparseStarts): refuted: The segment claim fails on the real block lists. On x4, 7 of 181 64 KiB windows contain no block start, because one block covers the whole window (blocks reach 109 KB). That gives a segment o... (research/explorations/paid-inversion-climb/synth/INV1/huffman.md)
- c8 Co-issued decode and queue: the Huffman batch and #3940's literal step in one in...: refuted: A block containing symbol 256 (nInUse 256, alphaSize 258; synthetic block in fj1_check.py section C). Huffman stages 256 as 0 in the 1 KiB chunk, and SymBuf.bytes stores 255 plus a pos256 ent... (research/explorations/paid-inversion-climb/synth/INV1/front-joint.md)
- c10 Pre-paired literal nodes: each literal run built as a terminal-only, already-fin...: checker STOP: The exactness claim stands but the body still fails the bar. Counts and arithmetic reproduce exactly with independent code: x1 lit 13,534, steps 84,488->70,954, puts, final and bands ide... (research/explorations/paid-inversion-climb/synth/INV1/bands.md)

## Queue

- cell-identifiers (cell, priority 0.91)
- cell-composition (cell, priority 0.90)
- cell-distinct (cell, priority 0.89)
- cell-algebra (cell, priority 0.88)
- cell-format (cell, priority 0.87)
- seed-dyn-rope-elim-fused-sealwire (seed, priority 0.52)
- seed-dyn-rope-elim-materialize-strips (seed, priority 0.51)
- seed-dyn-class-string-matching-prune (seed, priority 0.50)
- seed-dyn-census-floor-order (seed, priority 0.50)
- seed-dyn-rope-elim-materialize-arena (seed, priority 0.51)
- seed-dyn-links-tour-chase-prunes (seed, priority 0.50)
- seed-dyn-bands-tour-chase-prunes (seed, priority 0.50)
- seed-words-chainfold-nodebuild (seed, priority 0.53)
- seed-words-chainfold-merge-pass (seed, priority 0.52)
- seed-words-chainfold-pairedgap (seed, priority 0.52)
- seed-words-rankcut-level-composition (seed, priority 0.52)
- seed-words-chainfold-strips-bands (seed, priority 0.51)
- seed-words-aa-interval-fused-sealwire (seed, priority 0.51)
- seed-sys-output-l3-evict (seed, priority 0.53)
- seed-sys-chase-huff-coschedule (seed, priority 0.52)
- seed-sys-wire-run-contract (seed, priority 0.52)
- seed-sys-chase-mtf-coschedule (seed, priority 0.51)
- seed-sys-copy-phrase-spell (seed, priority 0.51)

Resume: rebuild args.state from pool.jsonl (one JSON object per candidate) and queue.json, then relaunch synth/workflow/pic-climb.js. Replay a candidate: read its file and check file; rerun its witness command from /home/user/mibz2.
