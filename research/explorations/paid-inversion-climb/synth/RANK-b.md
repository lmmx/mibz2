# Climb ranking (instance b) (checkpoint 1)

Tasks done 7 of 80; search effort: inventors 7, checkers 6, feed polls 0 (search effort is never charged to the decoder).
Savings are charged decoder CPU in x1 ms (bar 10.58), from counts and measured prices; none is a measured wall time. Native implementation and timing stay held until the blind calibration in ../synth/CAL passes.

## Shortlist (realistic saving >= bar, reproduced, semantics checked or proved)

(none yet)

## Survivors (charged ceiling >= bar), best first

(none yet)

## Below the bar (kept for composition, not refined)


## Pruned (12)

- b1 E2 STOP bound: at the measured 4.12 B/B, no traffic-neutral body or composition ...: inventor STOP: The map concluded that no single visit-structure change clears the bar and that the gap lies in front, construction compute and output memory behaviour. It missed that the call already ... (research/explorations/paid-inversion-climb/synth/C/b-seed-sys-output-l3-evict.md)
- b2 Rope-deferred word joins in elimination (V1 pure DFS, V2 hybrid N1/N2, V3 memois...: inventor STOP: Both kill-first prune conditions hold. Non-memoised expansion visits are 12.4x joins x1 (11.6x held out), and the copy share of BM8 elimination is 16.9-22.8% of the stage (17.8-22.9% Ir... (research/explorations/paid-inversion-climb/synth/C/b-seed-dyn-rope-elim-fused-sealwire.md)
- b3 Separate branch-free merge and compaction pass to a FoldedStream (1b), and the S...: inventor STOP: 1b is redundant: it equals 1a-bf at realistic prices (5.65 against 5.74) but adds two streaming passes and relocates the #3940-held ret_start producer. 1d on 1a-bf has its ceiling (10.4... (research/explorations/paid-inversion-climb/synth/C/b-seed-words-chainfold-nodebuild.md)
- b4 Huffman of the next Open block, one 4-lookup batch interleaved after each 12-hop...: inventor STOP: The ceiling, 7.8 ms x1 at the register-forced spill floor, is below the 10.58 bar even in a window model that overstates measured co-schedule gains 2.3-3.7x; spill-free (infeasible) it ... (research/explorations/paid-inversion-climb/synth/C/b-seed-sys-chase-huff-coschedule.md)
- b5 Inverse MTF (mtf_rle2 on master, front-ranks on 3e28f5db) of the next block insi...: inventor STOP: A measured analogue is negative at every L3 share, including the most idle (100% L3) case. MTF's uops overflow the ROB with one chase step, and the partner collides with the #3940 hold ... (research/explorations/paid-inversion-climb/synth/C/b-seed-sys-chase-huff-coschedule.md)
- b6 Seed as stated: branch-free level-batched flat rank-cut composition (FlatCells): inventor STOP: Flat cells are 5.29x (x1) / 5.18x (held-out) #4010's compositions before discovery, order or words are charged. 73.7% of strips sit in one cycle class, so roots-first level order does n... (research/explorations/paid-inversion-climb/synth/C/b-seed-words-rankcut-level-composition.md)
- b7 #4010 nested composition executed in level-synchronous (BSP) rounds: inventor STOP: Realistic 44.5 ms against 42.0 corrected (saving -2.5; +8.7 only against the stale 32.666 eliminate). The ceiling of 34.6 needs every action at its floor, which the 87% waits and L282's... (research/explorations/paid-inversion-climb/synth/C/b-seed-words-rankcut-level-composition.md)
- b8 E1 EvictOutput: retire each finished output line from the shared L3 with paced C...: refuted: Pricing counterexample, not exactness. Take the inventor's own realistic chain: wiring excluded, removal 0.835, cost 3.94. Remove the measured instruction share (4.84 ms x1) from its 17.50 ms... (research/explorations/paid-inversion-climb/synth/C/b-seed-sys-output-l3-evict.md)
- b9 FCLW2: forest-compressed lane walk on the first-return map to root images, with ...: checker STOP: Counts reproduce exactly from an independent implementation, on all 16 captures. x1: locates 45,807, jumps 48,343, segments 12,259, splits 2,638, bands 27,235 = production. Held-out: loc... (research/explorations/paid-inversion-climb/synth/C/b-seed-words-rankcut-level-composition.md)
- b10 Compact the live lanes in the chase's terminal drain and fill the freed window w...: checker STOP: My own replay of the shipped kernel reproduces every count exactly: drain 30.50% of quanta x1 and 26.91% dev; 129/399 quanta on x1-b325 and 214/687 on dev-b25; 2,388 k-changes x1. The in... (research/explorations/paid-inversion-climb/synth/C/b-seed-sys-chase-huff-coschedule.md)
- b11 Exact-chain fold (1a-bf) plus the P0 paired-gap layout on the gaps it leaves (1c...: checker STOP: Counts reproduce exactly from an independent replay. My stock replay equals production on 8/8 x1 blocks for 12 counters. Fold counts on the 8 x1 captures: init 53,584 -> 35,987, steps 84... (research/explorations/paid-inversion-climb/synth/C/b-seed-words-chainfold-nodebuild.md)
- b12 Branch-free join log in elimination, replayed in creation order into the unchang...: checker STOP: Exactness holds and the counts reproduce exactly, but the charged savings do not. Exactness was checked against my own byte-exact model of the shipped BM8 kernel and of V4 on all 16 capt... (research/explorations/paid-inversion-climb/synth/C/b-seed-dyn-rope-elim-fused-sealwire.md)

## Queue


Resume: rebuild args.state from pool.jsonl (one JSON object per candidate) and queue.json, then relaunch synth/workflow/pic-climb.js. Replay a candidate: read its file and check file; rerun its witness command from /home/user/mibz2.
