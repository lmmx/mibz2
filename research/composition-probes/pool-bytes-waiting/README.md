# Bytes waiting or blocks waiting? Re-reading the admission-window receipt with exact block sizes

Investigation `decoder-composition--pool-bytes-waiting` (lead 0), 8 December 2026. Read-only
accounting over one existing i9 bundle. No workstation slot, no pool intervention, no speedup claimed.

## Why

The admission-window receipt (`bench-pool-admission-window/20261208T100908Z-e2791500df3c`, bundle
`pool-admission-window/run-20261208T100913Z.tar.gz`, sha256 `cfd9c8b0…968958`, pin e2791500) is
VALID and **UNSEPARATED**: no window held active decoders within 5% of the default, so the frozen rule
could not put the cost on waiting or on concurrency. `pooltrace-wait-attribution` found that the held
block *count* carried its per-block model and that a size proxy (reference decode time) explained
less, but said its marks carried no byte counts, "so held bytes remain the natural mechanism".
`pool-output-writeback-bounds` result 3 noted that 46% of Wikidata x4's blocks are runts under
1.2 KiB, so a count and a byte total can tell different stories. This record asks which of the two,
measured exactly, predicts what the pool pays.

## Inputs

- The bundle above (raw_runs.jsonl: 12 rounds of four untraced and four traced nine-worker window
  arms, windows 9, 18, 36, 72, plus the stream decoder).
- `../pool-output-writeback-bounds/blocks_x4.tsv` (1,724 blocks' decoded bytes, stream order). The
  traced children also record `block_sizes`; the script asserts the two agree.
- `../oracle-crossing-timeline` bundle `run-20261207T090829Z` (sha256 `cb5c1741…`): the stream
  decoder's per-block reference decode time, via `../pooltrace-wait-attribution/attribute.py`
  unchanged, for the per-block test.

Already seen before registration: the window-level medians in the receipt's readback (#2829:
held blocks 3.9/7.8/11.0/50.1, MB waiting 0.32/0.94/2.13/21.32, active 3.72/6.35/7.07/6.51, wall
and DRAM per arm). Per-decode and per-block values had not been computed.

## Frozen question, tests and rule (registered before computing)

Per traced decode, over its timed span (first JobGot to last Taken), time-weighted means of:
**N** blocks waiting (Ready to Taken), **B** MiB waiting (each waiting block weighted by its census
decoded bytes), **A** active decoders (DecodeStart to DecodeEnd). Response per decode: the traced
child's own wall (ms) and DRAM (reads + writes, GB, each event idle-corrected as `physical.py` does).

- **T1, whole decode (48 traced decodes).** Fit `y = c + a·A + x·X` by least squares for X = N and
  X = B separately, for y = wall and y = DRAM. Score by leave-one-window-out prediction: fit on three
  windows' 36 decodes, predict the fourth window's 12; RMSE over all 48 out-of-sample predictions.
- **T2, per block.** For every traced block with reference ≥ 50 µs, `log(cpu/ref) = window effect +
  a·A + h·H + x·X`, where A, H are `attribute.py`'s overlapping active-decoder and Huffman-reading
  means over the block's own decode and X is either `attribute.py`'s held count F or the same held
  set weighted by census MiB (FB). Score by out-of-sample weighted RMSE (fit on even rounds, test on
  odd), and fit the joint model with both F and FB, 2,000 bootstrap resamples over decodes (seed
  20261208).

**Rule.**
- **BYTES-PREDICT** if B beats N on T1 out-of-sample RMSE by at least 10% for both wall and DRAM,
  and on T2 FB beats F out of sample and in the joint model FB's 95% interval is wholly positive
  while F's includes 0 or is negative.
- **COUNT-PREDICTS** if the same holds with the roles swapped.
- **NOT-SEPARATED** otherwise, naming which tests went which way.

**Milliseconds of the 16.** Observational: nothing is moved with standing. Beside the verdict, a
descriptive figure: under the T1 wall model for the winning predictor (both if NOT-SEPARATED), the
wall difference implied by taking the default window's X down to window 9's level at the default's
A, with a 95% interval from 2,000 bootstrap resamples over rounds.
