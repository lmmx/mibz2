# Predictions, frozen before any simulation or timing in this investigation

Source: v0.5.35 decoder at `0164e72d`. Input evidence read first, all from the i9 bundles
`direct-prefault-128k-i9/run-20261222T203020Z` and `decode-into/run-20261223T021718Z` and the
stage counters in `research/cost-map/results/i9-prices.json`.

**Observed, not explained by the cost map.**
- `LONGEST_LAT_CACHE.MISS` on the plain direct route: 78.2 M a call on Wikidata x4 (5.96 B a
  decoded byte), 127.0 M on 1,200 distinct blocks (9.53 B). The output is 1 B a byte.
- The same stage on the same units costs more cycles on the direct route than on the recycled
  one: wiring 2.21 to 3.76 a row, induction 86.7 to 97.6 a step, chase 6.81 to 7.82 a row.
  None of these stages writes the output.

**Hypothesis H.** The finished output is a stream of lines that will not be read again. In a
20 MB L3 shared by ten workers it evicts each worker's construction scratch, which the next
block then fetches again. The cost is billed to the stages that touch the scratch.

| | prediction | falsified if |
|---|---|---|
| P1 | cache model, one worker, last level 2 MB (a tenth of the i9's), direct route: 4 to 7 B of misses a byte on Wikidata x1 blocks, 7 to 11 on distinct blocks | under 3 on x1 |
| P2 | same model, the destination replaced by one reused block buffer: misses outside the emitter fall by at least half | they fall by under a quarter |
| P3 | native VM, one worker, L2 (2 MB) standing in for the share: evicting each finished tile makes planning (everything but the emitter) at least 5% faster | under 2% |
| P4 | native VM, four workers, fresh `decode_parallel`: evicting finished tiles gives call time at most 0.97 | interval includes 1 |

**Stop rule.** If P2 is falsified the output stream is not the evictor: H is rejected and the
misses are the scratch's own. If P2 holds and P3 and P4 both fail, the misses are real but
overlapped, and no eviction arm goes to the i9.
Budget: this session, VM only. An i9 arm needs its own registration.

## Round 1 outcome and round 2, frozen before the held-out corpora were built

**P1 missed.** The model gives 2.38 B a byte on x1 (floor was 3) and 8.1 on distinct blocks
(inside 7 to 11). **P2 is not decided by its arm**: a reused 900 KB buffer brings in as many new
lines as a fresh one, so it does not remove the output stream. H is not supported; eviction arms
are not run.

**What the model showed instead.** On distinct blocks 85% of last-level read misses are in
`room_segments`, the fallback walk. x1 has no full block on that route. In the 1,200-block corpus
21 full blocks (2.22% of bytes) are refused by `OpenCells::cap` at m/n 0.270 to 0.302, against a
cap of 0.27 n set in November. Forced through Open they cost 49.2 ms against 123.6 (0.31 to 0.52
each), 3.5% of the corpus's block work on one VM core. These 21 blocks chose the hypothesis, so
they do not test it.

**Round 2 question.** At what m/n does the 0.5.35 Open stop beating `Segmented`?

| | prediction | falsified if |
|---|---|---|
| R1 | blocks of other corpora (source code, documentation, JSON) with m/n in 0.27 to 0.33: Open at most 0.75 of `Segmented`, block by block median | median over 0.90 |
| R2 | break-even lies above m/n 0.36 | any band at or below 0.36 has median at or above 1 |
| R3 | the later 2,332 blocks of the distinct corpus: refused full blocks 1 to 3% of bytes, Open at most 0.55 on their sum | sum ratio over 0.75 |
| R4 | `text` never gets slower than 1.01 at a cap chosen below its lowest m/n | it does |

**Rule for the new cap.** The largest multiple of 0.01 n at or below which every 0.02-wide band
with at least five held-out blocks has a median ratio at most 0.90. Bands from Wikidata do not
vote.

## Round 2 outcome and round 3, frozen before the round 3 runs

**Round 2, by its own rule: the cap may rise to 0.28 n only.** R1 falsified and R2 falsified: the
0.28 band has median 1.07. R3 held on blocks 1,200 to 2,365 (11 refused, 0.527 on the sum, 1.35%
of block work); blocks 2,366 to 3,531 have no refused full block. Every captured block was faster
on Open (0.44 to 0.86). Every slow one built Open, had its capture declined (the RLE1 dictionary
edit, too many codes, or 2m > n) and then paid for the fallback too.

**The arm was not the production change.** It raised the cap inside `try_program` alone. In the
decoder the same cap decides the next step, `invert_and_unrle_runs`: a block whose capture is
declined would go on to Open's settled walk, not to `Segmented`.

**Round 3 arm:** `Cap::dense` at c n for c in 0.30, 0.33, 0.36, 0.40 with the 256,000-row limit
scaled away, in both places, record band unchanged (r/n < 0.21). Votes: every held-out full block
not from Wikidata whose route changes. New corpora are added to those of round 2.

| | prediction | falsified if |
|---|---|---|
| S1 | declined-capture blocks with m/n in 0.27 to 0.33 cost at most 0.95 of shipped (median) | median over 1 |
| S2 | at c = 0.33 all changed held-out blocks sum to at most 0.75 | sum over 0.9 |
| S3 | no held-out corpus is over 1.01 in total at c = 0.33 | one is |

**Rule.** Take the largest c for which the changed blocks added by that step have median at most
0.90, worst block at most 1.10, and no corpus total over 1.01. If none passes, 0.28 stands.

## Round 3 outcome and round 4, frozen before the round 4 code was run

**Round 3, by its rule: no c passes, 0.28 stands.** At c = 0.30 the 20 added blocks have median
0.542 but the worst is 1.20 (limit 1.10). S1 to S3 not met.

**Why.** Blocks over 1.10 all end in the plain walk. A declined capture throws away a finished
construction. `invert_and_unrle_runs` builds it again, and where its settled walk asks for a
retry `invert_runs` builds it a third time. This happens in the shipped decoder below the cap too.

**Round 4 arm (W): build once.** A capture that declines with the dictionary and links unedited
hands the construction to Open's own walk (the one `invert_runs` uses), then the usual RLE1
plan. A decline after edits still rebuilds. Caps as in round 3, W on in every arm but the control.

| | prediction | falsified if |
|---|---|---|
| T1 | W alone, cap unchanged: blocks whose capture is declined today cost at most 0.80 (median) | median over 0.95 |
| T2 | W with c = 0.33: every added held-out block at most 1.10 | one is over |
| T3 | output equal to libbzip2 on every corpus | any byte differs |

**Rule.** As round 3: the largest c for which each step's added blocks have median at most 0.90,
worst at most 1.10, and no corpus total over 1.01. T1 decides W by itself, without the cap.
Corpus totals use blocks of 65,536 bytes and more; five repeats, minimum per block.

## Round 4 outcome and round 5, frozen before the round 5 runs

**T1 held:** build-once alone, 8 declined blocks, median 0.789, worst 0.87; the 230 blocks it does
not touch read 1.002. **T2 falsified** at 0.33 (worst 1.47). At 0.30 the added blocks pass (median
0.570, worst 1.10) but the rule fails on corpus totals: `hdr` 1.038 and `md` 1.014. Neither has a
changed block, and `svg` reads 1.080 where the arms run the same code, so that criterion cannot
be read at five separate processes a cell. Not adopted on round 4; 0.33 and above are closed.

**Round 5, one candidate: build-once with c = 0.30.** One process per corpus, arms interleaved and
rotated, 15 rounds, per-block minimum, with a second copy of the control (A/A). Fresh corpora only
(new generators and new samples), plus Wikidata blocks 1,200 to 2,365.
**PASS** needs all of: changed blocks outside Wikidata have median at most 0.90 and worst at most
1.10; every corpus total at most 1.01, or inside its own A/A distance from 1; Wikidata total at
most 0.99; bytes equal everywhere. Otherwise c stays 0.27 and build-once goes on alone.
