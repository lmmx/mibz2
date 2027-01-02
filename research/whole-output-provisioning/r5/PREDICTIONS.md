# Predictions for `bench-decode-into-r5-i9`

Written 23 December 2026, before any i9 row. Known when writing: r4's i9 result; the fix on a 4-core VM (first call on x4 at 4 threads
1.009 [0.975, 1.044], six files 0.918); and one untimed-quality look on that VM in which the reader, at 4 threads, took about as
long as `into`. Ratios to v0.5.35's `decode_parallel` unless said.

| quantity | predicted |
|---|---|
| `plain`, x4 at 4 threads, first call | 1.00 (0.98-1.02); r4 had 3.180 |
| `plain`, six files at 4 threads, each once | 0.93 (0.90-0.96); r4 had 1.247 |
| `plain`, text at 4 threads, first call | 1.02 (0.98-1.06) |
| `plain`, smallest first at 10 threads | 1.00 (0.96-1.03), as r4: there each larger file still replaces the vector |
| `api`, 4 threads, first and later calls | 1.00 (0.99-1.01) |
| `into`, later calls, x4 and distinct | 0.845 and 0.895 (each within 0.015) |
| peak RSS of `plain` on x4 at 4 threads | as v0.5.35's, within 2%; r4 had 1,536 MiB against 933 |

| `into` over the reader | predicted |
|---|---|
| first call, x4, 10 threads | 0.80 (0.70-0.95): the reader copies every block into new pages on one thread |
| later calls, x4, 10 threads | 0.92 (0.80-1.02) |
| later calls, 4 threads | 1.00 (0.95-1.05): both copy, `into` on more threads |
| memory held between calls | the same within 10% |

Classes: NO LOSS, UNCHANGED twice, MATERIAL, NO COST, HOLDS, RESOLVED, WITHIN. Least sure: the reader at 10 threads.

Added the same day, still before any i9 row, with nothing above changed: eight VM rounds at 4 threads gave `into` over the reader as 0.989 first and 1.039
[0.999, 1.081] later on x4 (`results/vm.jsonl`).
