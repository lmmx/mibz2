# Frozen before new timings, 1 January 2027

One diagnostic run of v0.5.42 on the i9-10900K, default release build and toolchain.
Do not enqueue until #4233 is clear, the recipe is reviewed and a run is authorised.
Nothing here qualifies a decoder. Time limit 30 minutes for the prepared run, six
rounds, no discretionary repeats. Incomplete cells or missing instrumentation void
the corresponding conclusion. Preserve raw output, including failures.

* The original stage account uses only October Wikidata x1 or x4. Keep its eight
  December c02/c05 predictions and errors. For the challenger alone, use c02/c05
  as development data. Multiply predicted wall by the route's median measured /
  predicted ratio on these two chunks. This tests transfer of a bias, without
  reallocating that error to any stage. Their min/max give two scenarios, no
  guarantee of coverage. The corrected estimate is experimental.
* Test both forecasts and the output-byte baseline in frozen.json on December
  c01 and c06 only, whole blocks completely inside non-overlapping 32 MiB ranges.
  The extractor and count/reference checks do no timing. No time-based feature.
  SHA-256 of the precise compressed bytes and a decoded length and hash bind the
  inputs. No tuning, cell removal or replacement after the freeze.
* Alternate order between rounds. Each round uses the call counts of the published
  account. Compare the median unsampled wall across all calls against each frozen
  prediction. Bootstrap entire rounds (2,000 resamples, fixed seed, percentile
  95% limits). Report predicted minus observed milliseconds and percent of observed,
  mean signed error, mean absolute error, largest absolute error and fast count.
  Use equal weights. Transfer earns a follow-up only if all three of absolute bias,
  MAE and worst absolute error fall strictly against the stage account. No release
  promotion. Two chunks give no population interval.
* Separately sample calibration routes and matched OpenCells and LazyCells inversions
  at 1, 6, 8 and 10 workers. Require all events, at most 1% lost, at most 1% unknown
  sampled cycles per pass. Report unsupported stage/event cells as missing. Do not
  extrapolate a shared latency curve or use stalls as extra cycles. A profile of
  either kernel without its intended phase being observed is insufficient.
  No candidate wins from counters, Callgrind, self-fit or VM timings.

**Diagnostic addendum before any physical attempt.** The untimed census found
many more rows outside Open on development c02 than c05. Also sample whole on
these two files, same calls and passes. Compare fallback cycles/call and the
other stages against x4 and against each other. A missing counter stays
missing. This exploratory comparison changes neither the forecasts nor their
verdict. It cannot assign the parallel wall residual to one stage.

Report the phase's per-round demand and its within-kernel paired ratios to
one worker. Use the same six-round median bootstrap for those ratios and
for the unsampled elapsed ratio. Look for increased stall cycles per block
alongside increased elapsed time, checking instructions and reference cycles
for work and frequency changes. These exploratory comparisons are neither
multiplicity-adjusted nor causal estimates. The L2 demand and prefetch
pass checks the scope of LLC references. Missing fallback coverage on whole
c02 also makes that diagnostic insufficient.
