claim: decoder-composition--fallback-forward-table-cost
by: claude-code
outcome: partial
evidence: counts and page faults on a 4-CPU VM from #4110 at 7837a526 with a scratch change to `load.rs` (below); i9 rows of fallback-crossover/run-20261227T045934Z

# Correction: mixing tables is not the whole of the crossover's loss, and a hold would address most of it

`2026-12-27-fallback-crossover-readback.md` says the three-block losses are "well supported" as the cost of some blocks taking the smaller table while others do not. That is too strong. The verdict and the figures stand.

**Against it.** On the VM, from three blocks at three threads, `pattern` already takes the smaller table for 37 of its 44 blocks. The seven that do not can hardly turn the 6% gain of `always` into a 5% loss. (The i9's counts were not recorded.) `text-x8` takes it for 26 of 64, where mixing is a fair account.

**What else there is.** The two tables share a buffer. One ordinary block in a worker grows it to four bytes a row and touches it all, so a mixed decode pays the ordinary table's page faults and, for its other blocks, the smaller table's instructions. `always` never pays them. Median page faults of a process, reader, VM:

| | never | from three | from three, held | always |
|---|--:|--:|--:|--:|
| `pattern`, 3 threads | 6,529 | 7,144 | 6,860 | 4,161 |
| `text-x8`, 3 | 13,436 | 13,680 | 11,579 | 9,812 |

The i9's peak memory agrees: `pattern` at three threads, 28.2 MB never, 30.2 from three, 19.3 always. `pattern` is a 22 ms decode, so this start-up cost weighs most there. How the 11 points divide between the two causes was not measured.

**A consequence.** `always` is not a fair price for a switch that begins on the ordinary table. The readback's suggestion, a hold from three blocks, is therefore not shown to be safe on `pattern` at three workers.

**A better candidate.** From *four* full blocks, held for the next eight blocks. Blocks of `text-x8` that take the smaller table, reader, five decodes each, on the VM:

| threads | 3 and 4 | 5 | 6 | 10 |
|---|--:|--:|--:|--:|
| from four, as measured on the i9 | 0 | 17 to 31 of 64 | 32 to 42 | 34 to 55 |
| from four, held | 0 | 56 to 61 | 50 to 61 | 51 to 61 |

With three workers it never switches, and there the i9 read level or close to it from four blocks. With four, either nothing switches or nearly every block does; the first i9 run put every block switched at 0.91 on `text-x8`. It is a prototype of counts only. No time was measured, and the four-thread cell that failed is still the one to watch.

incidents: none
