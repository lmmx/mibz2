# Stage pools: scratch belongs to the stage

A worker owns symbols, rank queues, a strip list and a link table, and uses each for part of a block: symbols for 40% of a plan, strips
from 13% to 45%, queues from 13% to 78%, links from 40% to the end. While it spells it uses none. Ten workers so keep ten of each warm, or fail to,
where 1.8 to 4 are in use. Here a block borrows one of each from a stack the workers share and returns it after its last
read. The next block to start that stage overwrites lines that are still in the shared cache, instead of fetching dead ones from memory.

`stage-pools-v2.patch` applies to the pinned source, `29ce1ebc`. `stage-pools-v1.patch` is the first build: symbols not lent, strips held through
the wiring. No new `unsafe`; whole `Vec`s move through a mutex. **Research only. Nothing here was timed.**

**Exact because** each stage sizes and overwrites what it later reads, and already found another block's leftovers there. A buffer has one owner from
its first write to its last read. If a capture is refused after the symbols went back, the block is read again from the same bits,
and from then on no block returns its symbols early, so a hostile file cannot make every block be read twice.

## Corrections from wave 3's independent check (26 December)

- **No page-fault saving may be claimed for v2.** The first count was not paired. In eight randomised rounds later the same day
  (`../frames/faults.txt`) it was 833 +- 161 fewer on a first x4 call, from buffers whose growth depends on scheduling.
- "No block was read twice" holds for the files listed here, not for all. Where RLE1 more than doubles a block, the capture is refused
  after its symbols went away: `double.bz2` in the stress set does this. That call then stops lending symbols early.
- "0.5% more line accesses" compared two traces of different builds and is withdrawn. The instruction count is 4,800 more a block.
- The 32-byte-aligned build and an independent reading are now done: library tests pass on both, 3,090 fouled and 840 damaged decodes show no difference.
- Price: 20 to 22 cycles a line saved, net of the L3 hit, range 12 to 32, with only the L3 hits beyond the lines saved charged on top. **0 to 1.7 ms, centre about 0.8.**

## Counts

**Since these counts, the i9's traffic was read (`../TRAFFIC.md`).** It fits the random-victim rows best, where the pools save least: 2,822 to 3,488 lines a block.
At the i9's 10 to 33 cycles a line (already net of the L3 hit it becomes), less the locks, and with the half of those lines that are written in sequence worth less, that is **0.1 to 1.7 ms, centre
about 0.9**. With today's page-tape fill modelled as taking lines unread, the pools save 3,338 lines (random victims, file order). The replay behind these
counts missed the one difference between builds it was tested on, because it had no store that takes a line unread. v2 leaves every such fill in place.


Stop lines, set in wave 2's ranking before the build: under 2,000 lines a block saved in file order under any policy; any order that
loses; over 500 more faults. Scratch lines from DRAM a block, simulated from the traced build at its real return points, ten workers:

| policy, order | shipped | v1, queues | v1, queues and links | v1, all three | **v2** | saved |
|---|--:|--:|--:|--:|--:|--:|
| LRU, file | 15,872 | 13,116 | 11,696 | 11,927 | **9,443** | 6,429 |
| LRU, two shuffles | 15,514 / 16,381 | 13,951 / 14,589 | 10,992 / 13,494 | 11,127 / 13,808 | **10,706 / 11,879** | 4,808 / 4,502 |
| QLRU, file | 14,047 | 10,764 | 10,045 | 9,277 | **8,914** | 5,133 |
| QLRU, two shuffles | 14,187 / 14,905 | 11,597 / 12,981 | 10,221 / 12,435 | 10,393 / 11,924 | **9,457 / 10,449** | 4,730 / 4,456 |
| random, file | 19,774 | 18,036 | 16,804 | 16,994 | **16,449** | 3,325 |
| random, two shuffles | 19,975 / 20,750 | 18,441 / 19,190 | 16,554 / 18,226 | 16,998 / 18,173 | **16,487 / 17,928** | 3,488 / 2,822 |

v2 with a 14 MiB cache saves 5,767 to 6,517, with workers 30% apart in speed 4,502 to 4,520, on five cores with two threads each 4,462 to 5,711, at eight workers
3,777 to 5,774 and at four 300 to 453 (QLRU to LRU). Queues alone fail the first line (random, 1,738).

At 17 to 32 cycles a line from DRAM, 5 to 7 for the L3 hit it becomes, and an assumed 3,000 to 10,000 cycles of locks a block, that is **0.5 to
3.0 ms** of the x4 call at ten workers and about nothing at four. At the lowest prices on record it is about 0.3.

- **Outputs** identical on x4, x1 at 10, 4 and 1 workers, and five other files. 180 damaged inputs give the same bytes or the same error. All 351
  library tests pass, and the ignored x4 test, which also refuses every capture. No block of any file here was read twice.
- **Faults** beyond the output, 4 vCPU VM, ten threads, x4: 14,573 to 15,157 against 15,704 to 15,960. x1: 12,375 against 12,909. Text, eight
  pairs: 22,614 against 23,118 on average, within its noise.
- **Extra work:** eight short locks a block, never nested. The traced build makes 0.5% more line accesses than the shipped one.

Not done: any i9 count or time, #4104's patch on top, the 32-byte-aligned build, an independent reading of the patch.

## Reproduce

Apply `stage-pools-v2.patch`, then `count/instrument-v2.patch` for the counters and markers. `count/run`, `count/dmg` and `count/trace` are the three programs' `main.rs`; the traced one
needs `../replay/real/pick.py`'s excerpt. Then `count/cut.py DIR`, `count/stage.c` with `STAGE=30 REL=DIR/b2.rel COLS=16`, and `count/tab.py`. The v1 rows used
twelve columns. Rows: `../data/stage-pools-v1.txt`, `../data/stage-pools-v2.txt`.
