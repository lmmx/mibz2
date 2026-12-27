claim: decoder-composition--fallback-forward-table-cost
by: claude-code
outcome: partial
evidence: `evidence` branch at 2431570e, fallback-crossover/run-20261227T045934Z.tar.gz (sha256 0c27e60581790096a62b915b7b94a9474035c8d02d90c001c7253b982c64e7ac); PR #4110 at 7837a526; review 6518561170

# The fallback's two-byte table by load: OWNER OR REPAIR. One thread is repaired; the loss moved to the crossover

`bench-fallback-crossover-i9` ran once at the reviewed head, 04:59 to 05:58 UTC. The digest matches, all 2,800 decodes are valid, and the frozen scorer rerun offline gives the same files. The verdict is **OWNER OR REPAIR**: both crossovers read LOSS. Nothing is waived, and the feature stays off.

- **From three full blocks (2.25 M rows):** `pattern` through the reader is slower at three threads, 1.050 [1.036, 1.065], and at four pinned, 1.052 [1.033, 1.072]; so is `text-x8` at three, 1.034 [1.013, 1.056]. `random` at one thread reads 1.014, a secondary loss that the rule does not count under 1.05.
- **From four (3.15 M rows):** one cell, `text-x8` through the reader at four unrestricted threads, 1.032 [1.021, 1.044]. It lies above 1 in 15 of its 16 rounds.

Wall over the build without the table. `Always` takes it for every block, through the reader only:

| input, unrestricted | crossover | 1 | 2 | 3 | 4 | 6 | 8 | 10 | 20 |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `text-x8`, `BzReader` | three | 0.995 | 1.007 | **1.034** | 0.994 | 0.843 | 0.723 | 0.850 | 0.704 |
| | four | 0.984 | 1.000 | 1.016 | **1.032** | 0.933 | 0.741 | 0.939 | 0.757 |
| | always | | 1.030 | 1.001 | | 0.763 | 0.664 | | |
| `text-x8`, `decode_parallel` | three | 0.998 | 0.991 | 1.004 | 0.978 | 0.820 | 0.729 | 0.838 | 0.822 |
| | four | 1.001 | 0.986 | 0.990 | 1.008 | 0.945 | 0.761 | 0.867 | 0.867 |
| `pattern`, `BzReader` | three | 0.999 | 1.001 | **1.050** | 0.918 | 0.865 | 0.871 | 0.878 | 0.879 |
| | four | 1.006 | 0.992 | 1.000 | 0.967 | 0.879 | 0.893 | 0.885 | 0.880 |
| | always | | 1.173 | 0.939 | | 0.736 | 0.767 | | |
| `pattern`, `decode_parallel` | three | 0.991 | 0.996 | 0.967 | 0.868 | 0.856 | 0.858 | 0.920 | 0.911 |
| | four | 1.006 | 0.999 | 0.994 | 0.923 | 0.864 | 0.859 | 0.933 | 0.921 |

Guards: Wikidata, seven cells, 0.999 [0.995, 1.003] and 1.002 [0.997, 1.006]. The mixed stream's peak memory grows by 4 to 5%; from three blocks its upper bounds, 5.6% and 5.8%, pass the 5% limit, and from four the reader's, 5.4%. That alone would have read WEIGH MEMORY.

English Wikipedia, a secondary target that decides nothing: from three and from four blocks, 0.707 and 0.728 through the reader at ten threads, 0.782 and 0.861 through `decode_parallel`, 1.000 and 1.011 at one thread.

**Why.** The one-thread losses are gone. The new ones sit where the worker count only just reaches the crossover. There a block takes the smaller table only if every other worker is inverting at that moment, so one or two blocks pay its instructions while the rest keep the large tables and little cache is freed. The `always` arm shows it: with three workers, `pattern` is 6% *faster* when every block takes the smaller table and 5% *slower* when only some do. The same mixing gives up gain at higher counts: `text-x8` at six threads is 0.763 always, 0.843 from three blocks, 0.933 from four.

So the number is not the fault. Any crossover read from the instantaneous sum puts a mixed zone at its own worker count. This account is well supported for the three-block losses, where CPU time rises too. In the four-block cell CPU time is level (1.002) and only wall time grows, which fits a few slower blocks holding up ordered delivery, but that was not measured.

**Predictions missed.** The verdict (ACCEPT from four, two in three). `text-x8` at ten threads: 0.76 and 0.80 forecast from three blocks, 0.84 and 0.85 measured; 0.79 and 0.84 from four, 0.87 and 0.94 measured (`decode_parallel`, reader). At six from four: 0.86 forecast, 0.95 and 0.93 measured. The reader at three from three: 0.985 forecast, 1.034 measured; at four from four: 1.00 forecast, 1.032 measured. `pattern` through `decode_parallel` at ten: 0.77 and 0.80 forecast, 0.92 and 0.93 measured. `pattern` always at three: 1.05 forecast, 0.94 measured, so its break-even is between two and three workers, not near four. The two losing `pattern` cells, Wikidata, and one and two threads came close to forecast.

**What's next.** The feature stays off and #4110 is not merged. A repair would have to switch the whole group of workers together: hold the decision once three full blocks have been inverted at once, so that neighbouring blocks agree. The `always` arm prices that at three workers as level on `text` (1.001 [0.983, 1.020]) and faster on `pattern`. It would be a new mechanism under a new registration, and it runs only if Louis approves it. This run is not repeated.

incidents: the automatic signal refused the pin because no GitHub runner took its Intel macOS job; the manual dispatch set the tag under the standing macOS exception
