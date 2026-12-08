# Text's walk cliff on the i9 is all cycles at one clock, and it starts below eight cores

In one line: re-read within each event group, `text-walk-l3`'s bundle shows the same 4.88 GHz on 8 and on 10 pinned cores, so none of text's 10-over-8-core worker-CPU cliff is the all-core turbo. The "about 3.5% clock" in synthesis 47 and the verdict's "3.3% lower turbo" come from dividing one group's cycles by another group's task-clock. Against the six-worker cells, the eight-worker cell on 8 cores is already inflated. Its non-L3 stall per L1D miss goes 8.1 → 10.8 → 16.3 cycles from six workers to eight on 8 cores to eight on 10 cores.

- **Claim:** `explore` (recurring), no hold. It reads the bundle behind `fallback-walk-footprint`'s NOT-L3 verdict (held by another session, which owns that verdict and the narrowed question (3)). It does not re-apply the frozen rule, which stands.
- **Source:** `origin/evidence` 93df8c47, `text-walk-l3/run-20261130T065145Z.tar.gz`, SHA-256 `9bdebca00a7488c73b0def2fc9227e461962589dd1836b550eb0d3d87f0b8497`, recomputed here. Recipe at 829ff1c7: i9-10900K, governor `powersave`, text `ab gen` 16, 12 reps × 4 event groups × 4 cells.
- **Files:** `analyse.py` (`python3 -I analyse.py counters.jsonl`), `tables.txt` (its output).

## 1. The clock does not move

Group 3 counts `cycles` and `task-clock` in the same process, so it alone measures the clock. Its median is 4.882 GHz for the eight-worker arm on both 8 and 10 cores (range 4.854-4.896 and 4.857-4.894). The six-worker arm reads 4.876 and 4.886. Dividing group 0's cycles by group 3's task-clock reproduces synthesis 47's 4.92 → 4.75 GHz (here 4.915 → 4.753). That ratio is not a clock. In this bundle, group 3's 10-core runs simply ran more cycles than group 0's: the cliff is 1.277, 1.250, 1.266 and 1.321 in groups 0-3, and the control is 0.994-1.004 in every group. So the cliff is 1.25-1.32 in cycles, depending on the group, all of it at an unchanged clock. This agrees with the 28 November readback, in which the turbo bin steps between one and three active cores and is flat from four (`2026-11-28-explore-scanner-inflation-is-clock.md`).

**Consequence:** in synthesis 47 §4, "L3-hit stall growth plus about 3.5% clock" becomes L3-hit stall growth (and other cycles) at a fixed clock. A rescue that prices its gain from the stall share should not subtract a clock term.

## 2. The eight-core cell is not a clean baseline

| cell (text) | wall ms | task-clock ms | cycles | instr | L1D misses | LLC misses | non-L3 stall / L1D miss |
|---|--:|--:|--:|--:|--:|--:|--:|
| 6 workers, 8 cores | 55.4 | 343 | 1,685M | 1,782M | 68.4M | 1.57M | 8.1 |
| 6 workers, 10 cores | 55.9 | 345 | 1,692M | 1,780M | 68.2M | 1.54M | 8.1 |
| 8 workers, 8 cores | 60.0 | 417 | 2,048M | 1,831M | 69.1M | 2.22M | 10.8 |
| 8 workers, 10 cores | 66.7 | 550 | 2,615M | 1,821M | 69.3M | 2.17M | 16.3 |

- On the same 8 cores, eight workers already cost 1.215× six workers' cycles, for +2.7% instructions and the same L1D misses. The cliff the registration measured (10 over 8 cores) is the second step of a convex curve, not its onset. Against six workers, the eight workers on 10 cores cost 1.55× the cycles and twice the non-L3 stall per miss.
- The six-worker cells are identical on 8 and on 10 cores. Two idle cores change nothing. What raises the cost is more walkers running at once, consistent with section 1 of synthesis 47 (queueing on L3 hits).
- LLC misses rise from six to eight workers (1.57 → 2.2M, about +40%) but stay flat from 8 to 10 cores. So the six-to-eight step carries some capacity term that the 10-over-8 ratio hides. It is small in cycles: L3-miss stall goes 218 → 317M against non-L3 stall 554 → 748M.
- **For a walk-count cap (the rescue synthesis 47 sketches):** price it against the six-worker cells, not the eight-worker 8-core cell. The bundle's own walls give the target: 55.4 ms against 60.0 (8 cores) and 66.7 (10 cores), −8% and −17%. The 10-over-8 ratio understates what a cap at about six concurrent walks could recover at the shipped plans. This is derived from one corpus and one machine, not measured under a cap.

## Caveats

- Whole-process counters; the cells differ in how many threads are runnable (eight workers plus scanner and reader on 8 cores is oversubscribed: involuntary switches 24 against 6).
- Per-run concurrency (CPU / wall) is not usable as an explanatory variable here, because stalls inflate the CPU that defines it.
- Uncore frequency was not recorded. The core clock is flat, but the ring clock could still differ. The snoop cell that question (3) plans could add it.
