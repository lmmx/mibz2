# What the earlier handoff saved inside the API

The older [#3940 comparison](https://github.com/lmmx/mibz2/pull/3940)
saved **7.47% of the ×4 API wall at ten** in the default layout,
against the forecast of 7.2%. It saved 3.92% of the longer child wall.
The same change cuts very similar *milliseconds* from both. These are
archived i9 measurements on an older pair. Neither arm tests the new
sparse reconstruction.

[Prior and method](BOUNDARY-RULE.md) at `38fd21423` ·
[All 27 pairs of series](boundary.txt) · [Reader](boundary.py) ·
[Independent reference checks](boundary-inputs.txt). All 648 rows
passed. All 27 original child ratios, intervals, medians and RSS
ratios reproduced. The API uses the same paired log calculation
on the same rounds. Intervals below are 95% per cell. Median times
and ratios of paired times are different statistics.

| ×4 | Median API, base → ranks (ms) | Child ratio | API forecast | Observed API ratio [interval] |
|---|---|---:|---:|---|
| Default 10 | 138.952 → 128.744 | 0.96076 | 0.928 | **0.92535** [0.91524, 0.93557] |
| JCC32 10 | 139.779 → 128.795 | 0.95569 | 0.920 | 0.91934 [0.90100, 0.93805] |
| Default 20 | 138.381 → 127.901 | 0.96013 | 0.927 | 0.92415 [0.91052, 0.93797] |

Every point fell in its frozen band. Across all ten original Wikidata
cells the API ratio was smaller than the child ratio. Upper endpoints
were below one on all six ×4 and distinct comparisons. Control and
recompressed files are preserved in the record. This is a second
account of an existing comparison, with no new acceptance decision.

## Where the time came from

Positive means saved. Means add within each row. CPU and uncovered
are the [proxy partition](LEDGER.md) in ms per place. Outside is the
whole child less the API, including reading, verification and dropping
the output. Charged limits reflect independent adverse endpoints, not
confidence intervals.

| ×4 | Child | Outside | API | CPU proxy | Uncovered proxy | Charged CPU range |
|---|---:|---:|---:|---:|---:|---:|
| Default 10 | 10.283 | −0.174 | 10.457 | 10.771 | −0.314 | 7.728–13.994 |
| JCC32 10 | 11.675 | 0.316 | 11.359 | 11.431 | −0.072 | 8.465–14.644 |
| Default 20 | 10.233 | −0.328 | 10.561 | 10.655 | −0.094 | 8.201–14.250 |

The default saving was 1.457 ms above the 9 ms forecast, within
5–13. All three outside changes were under 2 ms absolute and
uncovered changes under 1 ms. Even the adverse nominal charged
savings cover more than half the mean API gains. Extra accounting
error still leaves 4.528, 5.265 and 5.001 ms respectively at
the lower end. On these clocks most of the gain came with a reduction
in **charged CPU**, including time spent stalled on CPU.

**Boundary caveat.** The original decision on CPU in the call assumed
all worker execution finished by API return. The [worker exit audit](EXIT.md)
found that assumption unproved. The signed test above holds for charged
CPU. The corresponding in-API attribution remains conditional on a limit
to the difference in late worker cleanup. This is a limitation of the
initial inference even though its numerical forecasts all held.

## Does the saving scale?

Fit to ×1 and ×4 alone, then check ×8. Entries are means in ms, with
residual measured minus fitted. Hole uses the proxy.

| Layout and role | Fixed | Per ×1 | Predicted ×8 | Observed ×8 | Residual | Hole residual |
|---|---:|---:|---:|---:|---:|---:|
| Default base | 6.311 | 33.422 | 273.690 | 271.534 | −2.156 | −0.298 |
| Default ranks | 6.369 | 30.794 | 252.718 | 248.969 | −3.750 | −1.356 |
| JCC32 base | 6.135 | 33.686 | 275.620 | 272.482 | −3.138 | −1.222 |
| JCC32 ranks | 6.066 | 30.863 | 252.971 | 249.756 | −3.216 | −1.098 |

All four mean API predictions are within 1.6% of observed, and every
hole residual is under 2 ms in magnitude. All four miss on the same
side. Keep the linear fit local. The slope drops about 2.63 or 2.82 ms
per 431 blocks while the intercept changes by less than 0.07 ms. This
is the pattern expected from avoiding repeated per-block work. It gives
little support here to attributing that gain to one fewer startup.
