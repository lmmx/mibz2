# Blood induction kernel: frozen comparison

Written after all development on the first corpus and before any held-out timing. The held-out blocks have so far been
used only for correctness (`verify`). Lightweight exploratory record: no outcome here qualifies a production change.

**Inputs.** Development: 233 blocks of `corpora/wikidata.bz2` (2,668,970 steps). Held-out: 89 blocks of the first 8 MiB
of chunk c07 of the 20261214 Wikidata dump (1,319,001 steps); no block's input appears in both.

**Quantity.** For each arm and round, nanoseconds of constructor plus elimination summed over the blocks. The constructor
is priced with the elimination because each arm must be handed a fresh arena. Arms run in a new random order at every
block. Ratios are taken within a round; the statement is the median and quartiles over rounds.

**Run.** Three processes of 41 rounds on the held-out capture, nothing else running. A verdict needs all three to agree;
otherwise it is "not separated". One attempt. If the shipped arm's per-round total has an interquartile range above 10%
of its median in a process, that process is repeated once and both are reported.

**Rule.** For a ratio A/B: A is *faster* when the median is at most 0.98 and the upper quartile is below 1; *slower* when
the median is at least 1.02 and the lower quartile is above 1; otherwise *level*.

| question | ratio | prediction from development |
|---|---|---|
| 1. What does safe Blood cost against the shipped unsafe kernel? | blood-v6-32 / rust-bm8 | slower, 1.02 to 1.06 |
| 2. Does the owned tail pay, in either language? | blood-owned32 / blood-v6-32; rust-owned32 / rust-v6 | no: level or slower |
| 3. Does Blood beat safe Rust on the same algorithm? | blood-owned32 / rust-owned32; blood-owned-sized / rust-owned-sized | no: level or slower |
| 4. What do the remaining tape bounds checks cost? | blood-v6-32 / blood-v6-sized | 1.01 to 1.03 |
| 5. What did reading the machine code buy? | blood-v6-first / blood-v6-32 | 1.3 to 1.4 |

The research question is answered *yes, Blood makes this easier to optimise* only if question 2 or 3 comes out *faster*
for Blood. Its safety side is answered by `mutants.py`, not by timing.
