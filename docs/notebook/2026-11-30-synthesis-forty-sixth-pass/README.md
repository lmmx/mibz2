# Synthesis pass 46: the pinned cliff is the kernel, three releases running

Inputs (SHA-256 checked against each `.sha256` on `origin/evidence`):
- `crossover/run-20261127T141422Z` (v0.5.15 `aaaee363`), `cf23c148…4073` (evidence `45ae3ff3`)
- `crossover/run-20261130T002501Z` (v0.5.21 `a9616449`), `28f56408…42af` (`ffc90f42`)
- `crossover/run-20261130T054722Z` (v0.5.22 `88178376`), `d8d604ef…245c` (`c628a785`)
- `release-scaling/run-20261130T053622Z` (v0.5.22 against v0.5.21), `645034e2…92d6` (`e57a1500`)

`analyse.py` reads each crossover's `runs.jsonl`; its output is `ratios.txt`. All cells are
Wikidata (11,854,933 B, SHA-256 checked in each console log), 10 rounds, pinned one CPU a core
at 4–10T and unpinned (`cpus: all`) at 12–20T.

## 1. The cliff has not moved in three releases

Default arm (`mibz2`), median wall / peak RSS:

| release | 4T (3 eager) | 5T (5 eager) | 6T (5 lazy) | 7T (7 eager) | 8T (6 lazy) | 7T/6T wall | 7T/6T RSS |
|---|--:|--:|--:|--:|--:|--:|--:|
| 0.5.15 | 0.1321 / 68 | 0.1144 / 98 | 0.0810 / 40 | 0.1033 / 130 | 0.0658 / 42 | 1.275 | 3.23 |
| 0.5.21 | 0.1321 / 69 | 0.1117 / 101 | 0.0796 / 41 | 0.1019 / 130 | 0.0650 / 42 | 1.281 | 3.16 |
| 0.5.22 | 0.1321 / 69 | 0.1130 / 103 | 0.0776 / 41 | 0.1015 / 126 | 0.0646 / 42 | 1.309 | 3.08 |

The worker counts are read from each run's `observed_threads`. At pinned 5T and 7T,
`trim_cell` has no entry, so the plan's own `Workers(T)` builds eager `Cells`
(`LAZY_FROM_THREADS` = 8). `unpinned_cell` got lazy 5T and 7T cells from journal §76; the
pinned map never did. Asking for 7 threads is 28–31% slower than asking for 6 and holds three
times the memory, and nothing merged between 0.5.15 and 0.5.22 touched that.

## 2. The same-thread contrast inside each bundle separates kernel from count

`mibz2-workers-w` is `Plan::Workers(T)` with no trim (`examples/ab.rs`), paired by round:

| T | workers-w vs default | 0.5.15 | 0.5.21 | 0.5.22 |
|---|---|--:|--:|--:|
| 6 | eager 6 vs lazy 5 | 1.296 [1.257, 1.336] | 1.340 [1.288, 1.357] | 1.304 [1.258, 1.361] |
| 8 | lazy 8 vs lazy 6 | 1.039 [1.011, 1.073] | 1.046 [1.020, 1.069] | 1.040 [1.009, 1.060] |
| 10 | lazy 10 vs lazy 7 | 1.059 [1.031, 1.089] | 1.043 [1.010, 1.087] | 1.072 [1.036, 1.088] |
| 5, 7, 9 | identical dispatch | 0.967–0.998 | 0.977–1.007 | 0.976–1.009 |

Pinned, two or three extra *lazy* workers past T−1 cost 4–7% of wall. One extra worker on the
*eager* kernel at 6T costs 30–34%, with 2.8–3.0x the RSS. If lazy 6 against lazy 5 is no worse
than 8T's two-worker step (1.04, an assumption), the eager kernel alone accounts for about
1.25–1.29 of 6T's 1.30. That agrees with §76's unpinned eager/lazy at 6 (1/0.737 = 1.36). The
identical-dispatch rows at 5, 7 and 9 give this harness's null (±3%).

**For `pinned-trim-cliffs-rescue`:** the cliff is mostly the kernel; freeing a core for the
scanner is the smaller term. Both candidate cells remove most of it: lazy T−1 (#1282's
`c406fee6`: 7T 0.670x, 5T 0.861x, measured), or lazy at the plan's own count (mirroring
`unpinned_cell`), derived here at about 0.74–0.80x of base at 7T (base / 1.25–1.36). That is
not measured, and it is worse than T−1 at 7T. At 5T the two are not ranked by this evidence:
lazy 5 is about 0.83x if pinned contention costs nothing (§76's unpinned 0.834), and the
measured lazy-4 point is 0.861x. Lazy 5 at 5T is a distinct worker count from `c406fee6`'s, so
it meets the claim's condition for putting 5T back in. Both at 5T together would be a
discriminating pair under one registration.

## 3. Scope correction to pass 45: release history is Wikidata

Pass 45 listed "release-to-release history" among the comparisons that text's moving input
affects. The §5 release-scaling and §5a crossover recipes decode Wikidata alone (one file, its
SHA-256 checked in each console log), so their release-to-release record is immune. v0.5.22
against v0.5.21 in release-scaling is a null at every thread count, 1 to 20 (each paired
interval includes 1.000, e.g. 8T 0.996 [0.989, 1.003]), and the default arm's medians agree
within 2.6% across the three crossover bundles at every T. That is #1703's "Wikidata neutral".
Text drift still reaches the §5c recalibration bundles, absolute text figures in DECODER.md
and the surface, and CI bench text figures read across commits.

## Caveats

These are three bundles on one machine. The 6T decomposition rests on the assumed lazy 5→6
step. The 7T and 5T lazy-at-T figures are derived, not measured. Cross-T ratios are unpaired
medians (different rounds and masks).
