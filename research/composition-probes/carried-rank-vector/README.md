# Carrying the rank packet in the front, instead of rebuilding it

**Verdict: STOP by the frozen rule.** The MTF front of #3940 can carry each run's packet of 16 ranks in a
register, and make its list move with one shuffle fewer, with exactly the same output. The front alone then
takes 0.917 to 0.953 of its time. A whole fresh `decode_parallel` call takes 0.971 to 0.995, but only one of
the four intervals excludes 1, and the rule asked for all of them. The gain is about 1% of a call at most.

[CONTRACT.md](CONTRACT.md) was committed before any timing; its three addenda were each committed before the
timing they concern. The code is pinned to `c92ce3b1`, #3940's head. All timings are from one shared 4-vCPU
Xeon VM (Golden Cove class), not the i9.

## What was built

For each run of 1 to 16 rows the front stores 16 consecutive ranks at a queue's end. It builds that packet
from the scalar rank count every time: move to a vector register, broadcast, add. Three changes, separable:

- **C**, the packet stays in a register and is advanced by its width, broadcast from a 68-byte table;
- **M**, the second half of the list moves by `alignr` and a mask, not two shuffles (V3b of the 19 December
  screen, here in a different loop);
- **T**, the tables are copied into the function's frame once a block. As statics, the address of each was
  rebuilt for every literal.

## Exactness

Every arm gave the same accept or decline, strips, queue links, cuts, counts, primary mark and every byte of
the queue buffer as the pinned front, in both builds: on all 618 blocks of Wikidata, `c07`, `text` and `runs`,
and on 600 to 1,500 damaged symbol streams a corpus. The front finishes 565 of the blocks and #3940's
admission keeps 359, all in the first two corpora, so only those are timed. Blocks of `records` and `random`
use symbol 256 and never reach this front; they test nothing here.

## The front alone

Paired medians of 15 rounds against the pinned front, default / JCC-32B. `wikidata` chose the arm; `c07` is
12 MB of a later dump and chose nothing.

| arm | `wikidata` (232 blocks) | `c07` (127 blocks) | instructions, micro-ops a literal |
|---|--:|--:|--:|
| pinned, second copy | 1.006 / 0.996 | 1.002 / 0.999 | 36, 42 |
| C | 0.998 / 0.979 | 0.995 / 0.978 | 36, 42 |
| M | 0.999 / 0.945 | 1.001 / 0.974 | 36, 41 |
| T | 0.950 / 0.944 | 0.967 / 0.981 | 35, 40 |
| C and T | 0.931 / 0.924 | 0.943 / 0.964 | 34, 39 |
| **C, M and T** | **0.926 / 0.917** | **0.936 / 0.953** | 34, 38 |

The premise was partly wrong. I expected port 5 to be the limit. The loop is limited by how many micro-ops
it issues, so C alone gained nothing: it dropped two vector operations and paid for a second address. More of
the gain comes from T than from C.

## Whole calls

Fresh `decode_parallel`, four workers, 40 paired rounds, against the pinned source; 95% intervals.

| | default | JCC-32B |
|---|--:|--:|
| `wikidata` | 0.995 [0.985, 1.006] | 0.989 [0.971, 1.008] |
| `c07` | 0.971 [0.951, 0.992] | 0.992 [0.971, 1.015] |

The front is about 41 of 280 ms of CPU a call, so 7% of it is about 1% of a call, near what this VM can
resolve. `text` and `runs` were not timed, since the rule had already failed.

**The first patch was 2 to 3% slower, resolved in all four cells** (`results/patch1/`). It held the same
algorithm, but took its table pointers from `black_box`'s return value, so the compiler no longer knew they
pointed into the frame and spilled them. Two tidier rewrites also compiled to other loops, whose hot paths
the script could not follow; neither was timed. The timed patch is the arm's own text, checked by its
disassembly first. So a change worth 1% here rests on register allocation that a small edit can undo.

## What is left

- **The i9 is a different case.** `llvm-mca`'s Skylake model puts the hot path at 7.86 cycles against 9.12,
  14% shorter, and nearly all of that is M: C and T without it do not improve the model. It is a model of
  one path without branch misses. If all of it came through in a front near 9% of `decode_parallel`'s cycles
  (the 0.5.33 share, for the older front), it would be 1.2% of a call.
- **Reopen** for an i9 kernel run of `front.patch` that shows the front at least 10% shorter in both builds,
  or a form whose hot loop does not depend on the compiler's register choices. Do it on #3940 once its own
  acceptance run is read, not before: it would change the pin that run measures.
- **Not checked,** because it stopped first: Miri, AddressSanitizer, the test suites and damaged files
  through the whole decoder on `front.patch`. Its unsafe loop has had no B5 review.

## Files

`build.sh OUT` overlays the pinned source and builds the probe in both layouts; `overlay.py` and `probe.rs`
are the arms and the harness (`carried FILE ROUNDS DAMAGED`). `hotpath.py` and `hotpath_symbol.py` cut the
hot path out of a binary for `llvm-mca`. `front.patch` applies to `c92ce3b1`. In `results/`, `t1` and `t2`
are the two timing rounds, `chk*` the exactness runs, `hotpaths.txt` the model, `patch1` and `patch2` the
whole calls. Inputs: `wikidata.bz2` as `bench/wikidata.json` pins it, the whole blocks in the first
12,000,000 bytes of `prefix/wikidata-20261214/c07.bin` on `bench-data`, and `ab gen DIR 16`.
