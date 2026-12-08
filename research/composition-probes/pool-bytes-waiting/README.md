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

## Result (8 December 2026)

`python3 analyse.py RUN TIMELINE` on the two extracted bundles prints `findings.json`. The census
matches every traced child's own block sizes exactly. This script's span (first JobGot to last
Taken) runs about 3% above the receipt's own N, B and A; the receipt's figures are in
`findings.json` beside them.

**Frozen verdict: NOT-SEPARATED.** Neither predictor passed either test.

| test | blocks waiting (N, F) | MB waiting (B, FB) | margin needed |
|---|---|---|---|
| T1 wall, leave-one-window-out RMSE | 31.2 ms | 31.6 ms | 10% |
| T1 DRAM, leave-one-window-out RMSE | 1.12 GB | 1.15 GB | 10% |
| T2 per block, out-of-sample weighted RMSE of log slowdown (44,736 blocks) | 0.1417 | 0.1419 | any |
| T2 joint model coefficient, 95% interval | +0.0044 [0.0020, 0.0068] per block | +0.0049 [0.0003, 0.0098] per MB | one wholly positive, other not |

The count fits fractionally better everywhere (1 to 2%), far inside the margin. In the joint
per-block model both coefficients stay positive, so neither displaces the other.

**Why they cannot separate here.** In this receipt, bytes waiting are, within 1%, 0.90 MB times
the number of *full* blocks waiting (MB against full blocks: 0.33 against 0.37, 0.97 against 1.08,
2.20 against 2.44 and 21.8 against 24.2 at windows 9, 18, 36 and 72). The runts add nothing to the byte total, and the full-block count fits
exactly as well as bytes do (T1 RMSE identical to four digits). Block by block, the byte-weighted
and plain held sets correlate 0.99: runts and full blocks wait together behind the same
head-of-line block. Runts fall from 91% of what waits at window 9 to 53% at window 72, but that
between-window difference is confounded with concurrency, and with four windows, it does not
decide anything.

**Milliseconds of the 16: none moved with standing** (read-only; no intervention). As a
descriptive figure, both T1 wall models fit the same data, but they attribute different amounts to
waiting. Taking the default window's waiting down to window 9's level, at the default's
concurrency, implies **6.3 ms [5.0, 10.7]** under the count model and **3.3 ms [2.2, 7.6]** under the
bytes model (95% intervals over rounds). The factor of two between them measures how unidentified
the size question is. It is not a range of effects. Both models are linear in active decoders
fitted across four windows, so the figures are model-dependent.

**Descriptive, not part of the rule.** Within a window, round-to-round wall correlates 0.96 to
0.99 with either measure of waiting at every window. DRAM correlates 0.98 at windows 36 and 72 but
not at 9 or 18 (−0.1 and 0.3). The wall correlation runs both ways (a slower round holds blocks
longer), so it is not evidence of cause. The DRAM pattern is the cleaner hint: once more than
about two full blocks wait, the decodes that hold more also move more traffic.

**What would separate bytes from count.** Varying the window or a uniform delivery delay (P4)
moves full blocks and runts together, so neither can answer this. A ballast arm can. At the default
window and nine workers, each finished block keeps one extra written 900,000-byte buffer until
it is Taken. Bytes waiting rise about five-fold, while the count and active decoders are unchanged
by construction. A no-ballast control is paired with it, with wall and whole-decode DRAM measured
as in the receipt. A runt-only ballast (the same buffer attached only to blocks under 64 KiB) would
raise bytes by the runts' share of the count alone. If wall and DRAM follow the added bytes, the
cost is held bytes, and P2 and P3 are aimed at the right quantity. If they do not, the count, or
what the count stands for (head-of-line stalls, buffer churn), is the operation.

Standing: re-analysis of one VALID i9 receipt at pin e2791500 under a rule frozen in this README
before computing. The gap is unchanged.
