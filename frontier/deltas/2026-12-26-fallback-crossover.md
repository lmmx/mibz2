claim: decoder-composition--fallback-forward-table-cost
by: claude-code
outcome: partial
evidence: src/bwt/forward/load.rs; src/runs.rs (`front_avx2_u8`, `TILED`); research/composition-probes/fallback-forward-table-cost/crossover/README.md; bench/fallback_crossover.sh; `evidence` branch at 5dfbc4f0, forward-fallback-adopt/run-20261226T211524Z.tar.gz

# The two-byte fallback table waits for company: a crossover in rows, not threads

`bench-forward-fallback-adopt-i9` found the smaller table a quarter faster at ten threads and slower at one, by up to 7% on `text` and 28% on `pattern`. Louis asked for that to be repaired as a dispatch calibration.

**Changed.** Fallback inversions add their rows to one process-wide sum while they run. A block takes the smaller table once that sum, with its own size, reaches 3.15 M rows: four full blocks. Below that it takes the ordinary table by the ordinary path. At one thread `text` and `pattern` run the base's instructions (800.3 M against 800.4 M, 539.4 M against 539.7 M). Counting records by tile was 3% of `text`'s instructions, so the front now does it only for a block that will use the count.

**Registered, not queued.** `bench-fallback-crossover-i9` tries three blocks, then four, against the build without the table: `text` and `pattern` at 1 to 20 threads through both APIs, with the first run's guards. No loss on `text` or `pattern` is delegated. About an hour, one attempt.

**In the release procedure.** Once the feature is a default, the worker-count sweep of RELEASING section 5c also measures the crossover against its neighbours and against no smaller table, and the release chain refuses a sweep that did not. The inputs that trigger it are the sweep's own: scheduling, table sizes, construction.

Next action: an independent review of the exact head, with B5 on the changed front, then Louis's yes to queue it.

incidents: none
