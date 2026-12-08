# Do delivery waits account for the pool's slower decode? (existing traces only)

Investigation `decoder-composition--pooltrace-wait-attribution` (lead 0, the ~16 ms whole-block
pool gap). Registered 8 December 2026 before any per-block analysis. Read-only analysis of i9
timelines already on the evidence branch: no workstation slot, no pool intervention, no production
change. It does not assume or pre-empt the admission-window diagnosis (lead 0a, #2819); it asks
what the existing traces can already say, and leaves a bound and a counterexample test either way.

## Question

The pool's post-Huffman decode costs 718.4 summed core-ms against 564.2 in the stream decoder with
the same kernel at the same clock (+154 core-ms, about 17 ms of wall at nine workers). Two
readings of the overnight STOPs (#2812, #2807) compete:

- **waiting**: finished blocks held for in-order delivery (output buffers live, read-ahead symbols)
  evict the decoding workers' working sets, so a block decodes slower the more finished output is
  held while it decodes;
- **concurrency**: a block decodes slower the more other workers are decoding (or reading Huffman
  symbols) at the same time, whatever is held.

Within one run, both quantities vary from block to block (pile-ups behind a slow block, start-up,
tail), and the same block is decoded by the stream decoder's workers in the `timeline` run. So each
pool block's decode can be paired with the *same block's* decode in the stream decoder, and its
excess regressed on what was held and what was running while it decoded.

## Data (evidence branch, sha256 verified before use)

| bundle | arms used | role |
|---|---|---|
| `oracle-crossing-timeline/run-20261207T090829Z` (cb5c1741…) | `Ca0nLt` (stream, real scanning, 8 workers, traced) | per-block reference decode |
| `oracle-crossing-pooltrace/run-20261207T094420Z` (f1e50115…) | `PCa0nLt` (9 workers) | fit |
| `oracle-crossing-pool8/run-20261207T095727Z` (d7637018…) | `PCa0nLt`, `P8Ca0nLt` | fit |
| `oracle-crossing-pool8/run-20261207T103622Z` (3b123857…) | `PCa0nLt`, `P8Ca0nLt` | held out |

## Per-block quantities (from the level-2 marks)

For each pool block b in a traced round: decode = `DecodeStart`→`DecodeEnd` in thread CPU time
(the level-2 field); reference = the median over the 12 `Ca0nLt` rounds of the same block's
decode CPU time; excess ratio r_b = decode / reference. Over b's own decode interval, time-averaged:

- **F**: finished blocks held for delivery (other blocks between `Ready` and the main thread's
  `Taken`), and **FW**, the same weighted by each held block's reference decode time (a size proxy,
  since the marks carry no byte counts);
- **A**: other workers decoding (`DecodeStart`→`DecodeEnd`);
- **H**: other workers reading Huffman symbols (`JobGot`→`DecodeStart`).

Blocks whose reference decode is under 50 µs (end-of-stream fragments) are excluded from the fit
and counted.

## Frozen rule

Model, fitted by least squares on the fit rounds, weighted by reference time:
`log r_b = c + bF·F_b + bA·A_b + bH·H_b` (and once with FW in place of F). Intervals: 95%
percentile bootstrap over rounds (2,000 resamples, seed 20261208).

Implied recoverable wall if nothing were held (F = 0, A and H unchanged):
`Δ = Σ_b decode_b·(1 − exp(−bF·F_b)) / workers` per decode, median over held-out rounds, with the
bootstrap interval of bF carried through. This is an **upper bound on what removing the hold could
buy through decode speed**, since wall is not purely summed work.

- **UNSEPARATED** if |corr(F, A)| or |corr(F, H)| over fit blocks ≥ 0.8: the traces cannot tell
  waiting from concurrency, and the comparison that would is the window sweep (lead 0a).
- else **WAIT-ACCOUNTS** if bF's interval excludes 0 (positive) and held-out Δ ≥ 4 ms (a quarter of
  the gap);
- else **WAIT-SMALL** if the upper end of held-out Δ's interval is below 2 ms;
- else **WAIT-UNRESOLVED**.

Also reported, not part of the verdict: the same model's held-out prediction error; the per-block
excess at A = 7 for nine against eight workers; how much of the +154 core-ms the fitted A and H
terms carry.

## Result (8 December, existing i9 bundles; observational, not a speedup)

Reproduce: extract the four bundles, then `python3 -I attribute.py TL POOLTRACE POOL8A POOL8B`
(frozen; `frozen-fit.json`), `posthoc.py`, `within.py`, `fold.py` (same arguments) and
`decompose.py TL POOL8B`. `findings.tsv` carries every number with its standing. The frozen
script later gained two extra per-block fields (F0, head-of-line share) for the post-hoc checks;
its frozen outputs are unchanged.

**Frozen verdict: WAIT-ACCOUNTS.** Paired block by block with the same block's decode in the
stream decoder, a pool block decodes about 1.4% slower for each finished block held for delivery
while it decodes (bF 0.0142 [0.0138, 0.0147]), separately from about 8% per other active decoder.
Held count and concurrency are nearly uncorrelated block to block (0.09), so the traces separate
them. Removing the hold entirely would, through decode speed alone, recover at most **9.6 ms
[9.35, 9.91] of the 16** on the held-out rounds.

Post-registration checks, labelled as such, keep it:

- **Not a slow head-of-line block causing its own pile-up.** Excluding every block that was
  blocking delivery at any moment of its decode (41%), or counting held blocks only at the
  instant decode starts, gives the same slope (10.5 and 9.4 ms).
- **Not block content.** Comparing each block only with itself across the 60 traced rounds
  (within-block fixed effects) gives a slightly larger slope: 11.1 ms over all arms, 12.5 ms at
  nine workers.
- **Count, not the size proxy.** Weighting held blocks by their reference decode time explains
  less (3.5 ms), and with both in the model the count carries the effect. The marks carry no byte
  counts, so this proxy is weak; held bytes remain the natural mechanism.
- **Part of it is the delivering thread's reading.** Held count correlates 0.75 with the
  delivering thread being busy folding while a block decodes. With both in the within-block
  model, held count accounts for **7.7 ms** and overlap with folding for **3.9 ms** at nine
  workers (6.0 and 2.8 ms at eight). Folding is required work; what could shrink is how much of it
  reads output that has already been evicted.

This is consistent with the 1.68 GB clue (#2822: the excess matches one write-back and re-read
of the output) and refines it: within one run, a block's decode slows in proportion to how much
finished output is waiting, not only with how many workers are decoding. It does not prove
causation; periods of global memory pressure could cause both pile-ups and slow decodes. #2822's
counterexample (the floor holds 9.3 blocks without paying the write-back) says the held count
alone does not decide traffic; together the two suggest the cost is held output *that is evicted
before delivery*, which the faster floor delivers before eviction.

## A falsifiable prediction for the window sweep (#2819), frozen before its receipt

The admission-window run varies the window at nine workers. Apply the frozen model above
(`frozen-fit.json`, F row, coefficients unchanged) to each window arm's own traced blocks and F,
A and H:

- the model predicts each arm's summed post-Huffman decode core-ms relative to window 36;
- **the waiting reading survives** if, across the window arms, the predicted and observed
  changes in summed decode core-ms agree in sign and the observed change lies within a factor of
  two of the predicted one wherever |predicted| ≥ 3%;
- **it is falsified** if F changes by at least 4 blocks between two arms with A held within 0.5
  and summed decode changes by less than a quarter of the prediction, or in the opposite direction.

Whoever reads the #2819 receipt can run this with `attribute.py`'s feature code on its timelines.

## What it leaves for algorithm work

Bound: a delivery path that never holds finished output (direct placement, or delivery without
an in-order hold) can recover at most about 10 ms of the 16 through decode speed (frozen 9.6;
post-hoc 7.7 to 12.5 depending on how folding overlap is assigned). It cannot close the gap
alone. The other identified term is concurrency (about 8% a decoder), which is the cost of
parallelism and not removable by changing delivery.
