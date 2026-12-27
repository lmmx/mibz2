# `bench-forward-fallback-adopt-i9`: may `forward-fallback` be a default?

Frozen on 26 December 2026, before any i9 run of this change or of either prototype. It decides a production default under
PERFORMANCE-POLICY section 2. It replaces two exploratory registrations that never ran: `bench-front-hist-psi-i9` (#4102) and
`bench-forward-psi-i9` (#4077).

**Question.** Blocks the open kernel declines (`text`, encyclopaedia articles) are inverted through a table of four bytes a row. Ten of those
tables are 34 MiB, and the i9-10900K's L3 is 20 MiB. `forward-fallback` uses two bytes a row, 19 MiB for ten. Is `text` faster for it, or its
peak memory smaller, at no cost to Wikidata?

**This is not progress on `decode_parallel`'s Wikidata x4 time.** That input's blocks take the open kernel. Here x4 is a guard.

## The change

- `src/bwt/forward.rs`: a forward table (row to successor) of 16-bit offsets, 30 to a 64-byte line with the line's base and byte. A block is
  cut into tiles of about 48 Ki rows, so that an offset reaches. `build` declines a block that does not fit that shape, and the ordinary table is
  used. The walk runs 32 lanes from up to 512 marks. From #4037 and #4102.
- `src/runs.rs`: the AVX2 front counts each record in its tile as it writes it. That histogram is what the constructor needs, and it replaces a
  second pass over the records. Anything that changes the records discards it.
- The table lies in the ordinary table's own buffer. A worker that meets both sorts of block keeps one buffer and not two.
- Needs AVX2, as the front does. No dispatch, thread count, window or error path changes.

**What differs from #4102's prototype.** Its front wrote the histogram through a raw pointer; here it is indexed with bounds checks, so one new
`unsafe` block is left, `words_mut`, which views `&mut [u32]` as `&mut [[u8; 2]]`. Its constructor's own histogram pass, for records without one, is gone: such records take
the ordinary table. The research path that rebuilds records from split runs (`split-flatq`) now discards the histogram too.

## Evidence so far (4-CPU VM, direction only)

This port against the same source without the feature, 30 to 60 paired rounds, candidate over base:

| cell | wall | peak RSS |
|---|--:|--:|
| `text-x8`, `decode_parallel`, 10 threads | 0.866 [0.852, 0.881] | 0.805 [0.795, 0.815] |
| `text-x8`, `BzReader::parallel`, 10 threads | 0.837 [0.821, 0.854] | 0.666 [0.647, 0.687] |
| `text-x8`, 1 thread | 0.916 [0.867, 0.967] | 0.830 [0.829, 0.832] |
| Wikidata x1, 1 thread | 1.007 [0.993, 1.021] | 0.997 [0.995, 0.999] |
| `runs`, 1 and 4 threads | 0.948 [0.922, 0.974], 0.972 [0.952, 0.992] | not read |
| mixed, 1 and 10 threads | 1.021 [0.987, 1.057], 0.986 [0.961, 1.012] | 1.026 [1.024, 1.028], 1.026 [1.001, 1.052] |

**It runs more instructions, not fewer:** at one thread `text` 1.41 times the base's, `pattern` 1.75, `runs` 1.21, Wikidata 1.0004, `random` and `records` 1.0000. What it saves is waiting on
memory, so the i9's smaller L2 could turn the balance either way. That is the main reason to measure it there.

#4102's panel, six rounds a cell at ten workers: fresh text wall 0.918 [0.766, 1.100], CPU 0.912 [0.764, 1.088], peak RSS 0.762 [0.736, 0.789]; fresh
English Wikipedia wall 0.878 [0.826, 0.933], RSS 0.790 [0.780, 0.800]; `pattern` wall 0.641 [0.535, 0.768]; Wikidata wall 0.960 [0.878, 1.050], RSS 0.998 [0.975, 1.022].

What the i9 has already shown of the stock decoder (`text-x8`, ten unrestricted threads, `bench-stream-pool-gate-i9`): 84.0 ms with ten walks at once,
69.7 ms with six. That gap is the pressure this change should relieve. The shipped file reader already keeps to six workers there.

## The run

**Arms.** One source, this commit's default build, without and with `forward-fallback`; both again with branches aligned to 32 bytes. In the three
cells that matter most the base also runs from a copy of its own binary.

**Cells.** 33 (`score.py grid`), 12 to 36 paired rounds, one process a decode, about 37 minutes with the builds.

| corpus | through | threads |
|---|---|---|
| `text-x8` (64 blocks, the registered text guard) | `decode_parallel`, `BzReader::parallel`, unrestricted | **10**; 4 and 20 |
| `text-x8` | `BzReader::new` | 1 |
| `text` | `BzReader`, one CPU a core | 1, 4, 10 |
| Wikidata x4 | `decode_parallel` and `BzReader::parallel`, unrestricted | 10 |
| Wikidata x1 | `BzReader`, one CPU a core | 1, 10 |
| 3,532 distinct Wikidata blocks | `decode_parallel`, unrestricted | 10 |
| `runs`, `pattern`, `records`, `random` | `BzReader`, one CPU a core | 1, 10 |
| mixed: 64 blocks, in turn taken, refused by shape and refused by size | both APIs, unrestricted | 10 |
| English Wikipedia (106 blocks, twelve pinned ranges) | both APIs, unrestricted; `BzReader::new` | 10; 1 |
| aligned layout: `text-x8`, Wikidata x4, x1 | as above | 10; 1 |

#4102's mixed stream had eight blocks for ten workers, so no worker had to meet both sorts. This one repeats it eight times.

**Rule** (`score.py`; paired geometric means, 95% t intervals). The first that applies:

| verdict | when |
|---|---|
| VOID | in any cell, Wikipedia's included: an error, a process that did not end normally, an output that is not the registered length and hash (from libbzip2), a round recorded twice, or no time or peak memory. Outside Wikipedia's cells, also a missing round |
| INCONCLUSIVE | the base against its own copy lies wholly outside 0.95 to 1.05 |
| OWNER OR REPAIR | a Wikidata loss; a `text` loss outside `bench/primary_tradeoff.py`'s envelope; a secondary corpus wholly above 1 with its point over 1.05 |
| NO GAIN | neither gain below |
| WEIGH MEMORY | a gain, but peak RSS may grow by more than 5% (upper bound) on the mixed stream, x4 through `decode_parallel`, or x1 through the reader |
| ACCEPT | a gain, and none of the above |

- **A gain** is read on `text-x8` at ten unrestricted threads, through either API, with intervals that hold for both at once. Speed: wall at
  most 0.95 with wall and CPU wholly below 1. Memory: peak RSS wholly below 0.90, which section 2 accepts when no primary corpus is slower.
- **A loss** on Wikidata or on `text` is a cell wholly above 1 by the interval that holds for all of that corpus's cells at once, or all of
  them averaged wholly above 1. A cell above 1 by its own interval alone is printed.
- **English Wikipedia is a secondary target and is reported in its own table.** Its times, its memory and its absence decide nothing. A wrong output or a crash there voids the run like any other.
- The x4 reader's peak RSS varies by 8% from run to run on this i9, too much for a 5% bound. It is printed and not judged.

**Can it tell?** `score.py power`: the whole rule simulated 200 times at the paired noise of this i9's recorded bundles (one round's wall: `text-x8`
5.5% at ten threads, `text` 4.1%, Wikidata x4 2.1%, x1 1.2%).

| if in truth | verdict |
|---|---|
| nothing changes | NO GAIN 89%, OWNER OR REPAIR 11% |
| `text` 5% faster, memory level | ACCEPT 69% |
| `text` 8% faster, memory level | ACCEPT 94% |
| `text` 3% faster, a fifth less memory | ACCEPT 94% |
| `text` 1% slower, a fifth less memory | OWNER OR REPAIR 90% |

A Wikidata loss of 0.5% in every cell is caught 88% of the time and one of 1% always. In x4 through `decode_parallel` alone, 1% is caught 36% of
the time and 2% 96%.

**Predictions.** `text-x8` at ten: `decode_parallel` 0.86 (0.76 to 0.95), the reader 0.96 (0.90 to 1.00), since it already keeps to six workers.
At one thread 0.95 (0.90 to 1.00). Peak RSS on `text-x8` 0.80 (0.72 to 0.88) through the reader and 0.85 (0.78 to 0.92) through `decode_parallel`, whose output is part of it.
Wikidata 1.00 (0.995 to 1.005). `pattern` 0.70 (0.55 to 0.85). English Wikipedia 0.92 (0.85 to 1.00). `runs` 1.00 (0.95 to 1.04). Mixed RSS 1.026 (1.00 to 1.05), so its limit of 1.05 may well be met by little.

**Why more than 30 minutes, and why not something cheaper** (policy section 4a). It decides a default and what the two exploratory runs would have led to, a second i9 run for
adoption. The effect is ten walks sharing this machine's L3, which no VM or simulator we have shows. About half the time is guards.

**After.** ACCEPT: `forward-fallback` joins the defaults. WEIGH MEMORY: the same if the recorded weighing favours it. OWNER OR REPAIR: diagnose
the named cell. NO GAIN: remove the feature and keep the record. INCONCLUSIVE and VOID decide nothing. No second run to chase a pass.

## Why #4077 is not needed

- It measures the older `strip` (#4037) on `10ffe9de`, before 0.5.38, with the separate histogram pass and the second buffer that this change removes. That form would not ship.
- It is exploratory, so neither a pass nor a failure could decide a default. After a pass this run is still needed. After a failure it is too, because the likely causes
  (constructor cost, two buffers) are what was changed.
- Its one question that outlives it, whether the memory saving and the speed at ten workers carry over to the i9, is this run's headline cell.
- What is lost: `w10` fixed-concurrency cells, and the cost of the separate histogram pass on the i9. No decision turns on either.
