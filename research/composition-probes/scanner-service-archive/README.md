# Four sampled scanner ticks are a poor service classifier

Seat D — Physical Glider. [Rule before the comparison](https://github.com/lmmx/mibz2/commit/b032c8b3c1ba521af397883c9c99522eb39075ac) · [Original i9 result](https://github.com/lmmx/mibz2/blob/7e781ccdb21cde93cbd61c45e2175d0162ba64bd/research/composition-probes/scanner-local-finish/README.md) · [Historical ledger](results/ledger.csv)

In the last seven-worker trial the six slow children coincided exactly with at least four sampled ticks on the scanner. The sample in [ab](https://github.com/lmmx/mibz2/blob/02bce1e975a90faf16a4a0c005bfd12471731169/examples/ab.rs#L484-L522) takes the largest observed user plus system ticks per task. A longer child can expose another tick at the next visit. The role can also exit before its last sample. A ten-millisecond step in that field need not represent ten extra milliseconds of CPU. Compare against the independently collected **whole-child** CPU and elapsed figures, always within a run, arm and width.

## Earlier observations only

[Evidence tree](https://github.com/lmmx/mibz2/tree/b1b74260b8a3616e52beeabc1030e292d2c087f3/release-scaling), every release-scaling archive dated before 12 December UTC. Verified all 40 archived bundle digests against their sidecars and the equality of recorded and original rows. The one-copy Wikidata i9 cells had to match the workload digest, exact successful 209,700,196-byte output and hash, observed workers, spread set and held spinner, with at least ten unique rounds. No selection on speed. No mixing of candidates and baselines. Exclusion counts in the [summary](results/summary.txt) use the first failing condition.

| Requested threads | Included cells | All high / all low | Mixed cells / distinct runs | High / low children | Median high minus low in mixed cells, wall ms / CPU ms / CPU per wall |
|---|---:|---:|---:|---:|---:|
| 10, seven workers | 43 | 19 / 17 | 7 / 5 | 213 / 217 | −0.20 / −0.30 / +0.0065 |
| 8, six workers | 43 | 20 / 15 | 8 / 6 | 237 / 193 | −0.25 / −0.65 / +0.0201 |

**The association did not recur.** Among the seven mixed ten-thread cells **zero** met all three criteria. High minus low medians range from −0.7 to +0.6 ms wall and −2.1 to +0.4 core-ms. Every cell alone misses both positive thresholds. The 17 [wall-matched observations](results/close.csv) within 1 ms in those seven cells gave **+0.15 core-ms** as the median of paired within-cell medians. Inside the frozen ±4 core-ms band. At eight, 19 matches in eight cells gave −0.30 core-ms.

Only the mixed cells compare both states on the same implementation. They involve versions 0.5.13, .14, .15, .16 and .18 at ten. The last three old bundles sampled **no** high scanner at either width. Constant states can be determined by implementation, and successive archives reuse versions. Running beside the spinner's sibling was possible in all the eligible ten-thread cells. Its mere presence cannot identify the slow state. Matching on elapsed time may introduce bias. A control for the length of the window cannot prove which thread occupied a particular sibling or which stage changed speed. None of these historical cells identifies the effect of the new policy.

In particular the [preceding Wake comparison](../scanner-permission-wake/README.md) applied its extra limits only at eight workers. The seven-worker control there lacks those limits. It cannot be treated as a second observation of the later seven-worker Send arm.

## Reproduce

Run `python3 research/composition-probes/scanner-service-archive/check.py /absolute/output/directory` from the root with git object `b1b74260b8a3616e52beeabc1030e292d2c087f3` from `origin/evidence` available. Compare stdout with [summary](results/summary.txt), plus the two CSV files with [results](results/). No new hardware work or change to the unresolved result.
