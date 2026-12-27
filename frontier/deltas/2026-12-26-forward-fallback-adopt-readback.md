claim: decoder-composition--fallback-forward-table-cost
by: claude-code
outcome: partial
evidence: `evidence` branch at 5dfbc4f0, forward-fallback-adopt/run-20261226T211524Z.tar.gz (sha256 9bec10391c2c1c15bf9df2a6eaff96fe601642ca9d1fb16b8d9504c617424fd8); PR #4110 at ce547509; review 6516588281

# The fallback's two-byte table: OWNER OR REPAIR. A quarter faster at ten threads, slower at one

`bench-forward-fallback-adopt-i9` ran once at the reviewed head, 21:15 to 21:41 UTC. The digest matches, no decode failed, and the frozen scorer rerun offline gives the same file. The verdict is **OWNER OR REPAIR**, for losses on `text` at one thread and on `pattern` at one thread. Neither is waived.

With the table over without it, wall [95%] and peak RSS:

| cell | wall | peak RSS |
|---|--:|--:|
| `text-x8`, `decode_parallel`, 4 / 10 / 20 unrestricted threads | 0.913 / **0.723** / 0.720 | 0.877 / 0.832 / 0.834 |
| `text-x8`, `BzReader`, 4 / 10 / 20 | 0.912 / **0.761** / 0.680 | 0.675 / 0.632 / 0.675 |
| `text`, `BzReader`, one CPU a core, 1 / 4 / 10 | **1.033** / 0.964 / 0.807 | 0.779 / 0.741 / 0.642 |
| `text-x8`, `BzReader`, 1, default / aligned layout | **1.052** / **1.070** | 0.834 / 0.835 |
| `pattern`, `BzReader`, 1 / 10 | **1.284** / 0.715 | 0.743 / 0.661 |
| mixed, `BzReader` / `decode_parallel`, 10 | 0.825 / 0.767 | 1.027 / 1.038 |
| Wikidata, all seven cells | 0.995 [0.991, 0.999] | level |
| `runs`, `records`, `random` | level | level |

English Wikipedia, a secondary target that decides nothing: 0.677 through the reader at ten threads, 0.646 through `decode_parallel`, 1.058 at one thread.

**Why.** The smaller table takes more instructions and saves shared cache. One worker has no cache to save. The gain grows with the workers that are on the fallback at once: three at 0.96, four 0.91, six 0.76 to 0.81, seven 0.72, eight 0.68.

**Predictions missed.** `text-x8` at ten: 0.86 and 0.96 forecast, 0.72 and 0.76 measured. At one thread: 0.95 forecast (from a VM), 1.05 measured. The reader's peak RSS: 0.80 forecast, 0.63 measured. English Wikipedia: 0.92 forecast, 0.68 measured. `pattern` at ten, the mixed stream's memory and Wikidata came as forecast.

**What's next.** The feature stays off. #4110 is being repaired: the smaller table only while enough fallback blocks are inverted at once, with a new registration that measures where that point is. It needs review and Louis's yes before it runs.

incidents: none
