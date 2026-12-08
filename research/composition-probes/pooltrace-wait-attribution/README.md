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
