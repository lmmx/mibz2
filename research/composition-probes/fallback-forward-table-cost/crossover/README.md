# `bench-fallback-crossover-i9`: from how much concurrent fallback work does the smaller table pay?

Frozen on 26 December 2026, before any i9 run of this change. It answers the verdict of `bench-forward-fallback-adopt-i9`, OWNER OR REPAIR
(`../adopt/README.md`), which stands as recorded. It decides a production default under PERFORMANCE-POLICY section 2. One attempt.

**What went wrong.** The two-byte forward table was used for every block the open kernel declines. On the i9 that made `text` and `pattern` 20 to 35% faster at ten threads
and slower at one: `text` by 3 to 7%, `pattern` by 28%. The table costs more instructions and saves cache. With one table in use there is no cache to save.

**The repair.** A block takes the smaller table only while enough fallback inversions run together. Otherwise it takes the ordinary one, by the ordinary path.

**Added on 27 December 2026, before any data.** Master now has #4111 (H81, a new strip constructor for the open kernel), and this source is merged with it. Both arms are built from this one commit, so H81 is in the base and in the
candidate alike. It does not touch the fallback. Cells, rounds, rule and forecasts are unchanged; Wikidata's absolute times will be lower than in the first run.

**This is not progress on `decode_parallel`'s Wikidata x4 time.** That input's blocks take the open kernel. Here x4 is a guard.

## The change

- `src/bwt/forward/load.rs`: each fallback inversion adds its rows to one process-wide sum while it runs, whichever table, API or decoder it serves. A block reads the sum as its
  front begins and takes the forward table if the sum, with its own block size, reaches the crossover.
- `src/runs.rs`: the front counts records by tile only for such a block (`TILED`). Counting costs `text` 3% of its instructions, so leaving it out is what makes the low end free.
- Nothing reads the CPU's model, the thread count asked or the kind of input. No dispatch, worker count, window or error path changes.

**Why not a thread count.** At ten threads the reader runs six workers and `decode_parallel` seven. At four, the reader runs three pinned and four unpinned. Some workers may be on blocks another
kernel takes, and two decoders in one process share one cache. The sum of rows sees all of that. It is also in the unit that fills the cache: an ordinary table is four bytes a row.

## The price, from the i9 cells already measured

Candidate over base when every block takes the forward table (`forward-fallback-adopt/run-20261226T211524Z`), by the workers that used CPU:

| workers | 1 | 3 | 4 | 6 | 7 | 8 |
|---|--:|--:|--:|--:|--:|--:|
| `text`, `text-x8` | 1.03 to 1.07 | 0.96 | 0.91 | 0.76 to 0.81 | 0.72 | 0.68 |
| `pattern` | 1.28 | | | 0.72 | | |

A line through the logs puts `text`'s break-even near two workers. `pattern` has two points; scaling `text`'s curve to them puts its break-even near four. That is a model, and the cells at two, three, six and eight threads are here
to test it. `pattern` therefore sets the crossover: **four full blocks at once, 3.15 M rows, is the forecast, and is what the source ships.** Three blocks, 2.25 M rows, gains more
on `text` at four threads and is expected to lose on `pattern` at three.

How often each crossover chooses the forward table, counted on a 4-CPU VM (`decode_parallel` / reader; the i9's workers may overlap differently):

| | 1 and 2 threads | 3 | 4 | 6 | 10 |
|---|--:|--:|--:|--:|--:|
| `text-x8`, 64 blocks, from three | 0 / 0 | 24 / 29 | 23 / 27 | 52 / 55 | 52 / 54 |
| `text-x8`, from four | 0 / 0 | 0 / 0 | 0 / 0 | 43 / 47 | 46 / 36 |
| `pattern`, 44 blocks, from three | 0 / 0 | 36 / 37 | 36 / 38 | 37 / 35 | 36 / 33 |
| `pattern`, from four | 0 / 0 | 0 / 0 | 0 / 0 | 35 / 32 | 32 / 30 |

**At one thread the instructions are the base's:** `text` 800.3 M against 800.4 M, `pattern` 539.4 M against 539.7 M.

## The run

**Arms.** The base is this source without the feature. The candidate build runs at each crossover, set for the process, so both are measured from one binary. At 2, 3, 6 and 8 threads the reader also
always takes the forward table, which prices it at the missing counts and decides nothing. In the two cells that carry the gain the base also runs from a copy of itself.

**Cells.** 60 (`score.py grid`), 12 to 24 paired rounds, one process a decode, 2,800 decodes, about an hour with the builds.

| corpus | through | threads |
|---|---|---|
| `text-x8`, `pattern` | `BzReader`, `decode_parallel`, unrestricted | **1, 2, 3, 4, 6, 8, 10, 20** |
| `text`, `pattern` | `BzReader`, one CPU a core | 1, 4, 10 |
| Wikidata x4 | both APIs, unrestricted | 10 |
| Wikidata x1 | `BzReader`, one CPU a core | 1, 10 |
| 3,532 distinct Wikidata blocks | `decode_parallel`, unrestricted | 10 |
| `runs`, `records`, `random` | `BzReader`, one CPU a core | 1, 10 |
| mixed: blocks taken, refused by shape and refused by size, in turn | both APIs, unrestricted | 10 |
| English Wikipedia | both APIs, unrestricted; `BzReader` | 10; 1 |
| aligned layout: `text-x8`, `pattern`, Wikidata x4, x1 | as above | 10; 1 |

**Rule** (`score.py`; paired geometric means, 95% t intervals). VOID and INCONCLUSIVE are read first, for the whole run:

| verdict | when |
|---|---|
| VOID | in any cell, Wikipedia's included: an error, a process that did not end normally, an output that is not the registered length and hash, a round recorded twice, no time or peak memory, or a row that is not registered. Outside Wikipedia's cells, also a missing round |
| INCONCLUSIVE | the base against its own copy lies wholly outside 0.95 to 1.05 |

Then each crossover is read by itself, three blocks first and four second. **The first that passes is the one adopted.**

| reading | when |
|---|---|
| LOSS | a loss on Wikidata, `text` or `pattern`; or `runs`, `records` or `random` wholly above 1 with its point over 1.05 |
| NO GAIN | neither gain below |
| WEIGH MEMORY | a gain, but peak RSS may grow by more than 5% (upper bound) on the mixed stream, x4 through `decode_parallel`, or x1 through the reader |
| ACCEPT | a gain, and none of the above |

- **A loss** is a cell wholly above 1 by the interval that holds for all of that corpus's cells at once, or a group averaged wholly above 1. The groups are each corpus, and also `text` and `pattern` at
  up to four threads, so that a gain at ten cannot hide a small loss at two. **No loss on `text` or `pattern` is delegated:** the policy's envelope, which the first run applied to `text`, is not used, and `pattern` is judged like `text`.
- **A gain** is read as in the first run: `text-x8` at ten unrestricted threads through either API, wall at most 0.95 with wall and CPU wholly below 1, or peak RSS wholly below 0.90, with intervals that hold for both APIs.
- If neither passes, the verdict is OWNER OR REPAIR where either lost and NO GAIN otherwise.
- **English Wikipedia is a secondary target, reported in its own table.** Its figures and its absence decide nothing.

**Can it tell?** `score.py power`, 200 simulated runs at the first run's own noise:

| if in truth | verdict |
|---|---|
| 8 to 20% faster from six threads, level below | ACCEPT 98% (three blocks 90%, four 8%) |
| and three blocks lose 3% on `pattern` at 3 and 4 threads | four blocks accepted 90%, OWNER OR REPAIR 10%, three blocks never |
| and both lose 2% on `text` at 2 to 4 threads, or 3% at one | OWNER OR REPAIR 100% |
| and both lose 1% on `text` at one thread | OWNER OR REPAIR 38% |
| and both lose 1% on Wikidata; 0.5% | OWNER OR REPAIR 97%; 32% |

**It cannot exclude a loss under about 2% at one thread by timing.** What excludes it is that one-thread decodes run the base's instructions, checked above.

**Predictions** (wall over base).

| | from three blocks | from four |
|---|--:|--:|
| `text-x8`, 1 and 2 threads | 1.00 (0.99 to 1.01) | 1.00 (0.99 to 1.01) |
| `text-x8`, 3; 4 | 0.985 (0.96 to 1.01); 0.96 (0.92 to 1.00) | 1.00 (0.98 to 1.02) |
| `text-x8`, 6; 8 | 0.83; 0.77 (each ±0.06) | 0.86; 0.80 (each ±0.07) |
| `text-x8`, 10, `decode_parallel`; reader | 0.76; 0.80 (each ±0.06) | 0.79; 0.84 (each ±0.07) |
| `pattern`, 1 and 2 | 1.00 (0.99 to 1.01) | 1.00 (0.99 to 1.01) |
| `pattern`, 3 | **1.04** (0.99 to 1.10) | 1.00 (0.98 to 1.02) |
| `pattern`, 10 | 0.77 (0.68 to 0.88) | 0.80 (0.70 to 0.92) |
| always, `pattern` at 2; 3 | 1.14; 1.05 (each ±0.08) | |

Wikidata 1.00 (0.995 to 1.005). Verdict: ACCEPT 3150000, about two in three; ACCEPT 2250000, about one in five.

**Why an hour, and why not something cheaper** (policy section 4a). It decides a default. The effect is several tables sharing this machine's L3, which no VM or simulator we have shows, and the counts between one and ten threads have never been measured.
About 40% of the time is guards.

**After.** ACCEPT: `forward-fallback` joins the defaults at the crossover named, by changing one constant if it is not the one shipped. WEIGH MEMORY: the same if the recorded weighing favours it. OWNER OR REPAIR and
NO GAIN: it stays off, and the cell is diagnosed. INCONCLUSIVE and VOID decide nothing. No second run to chase a pass.

## How it stays right

The crossover holds for one set of worker counts, one cache and one cost of building each table. Once it is a default, the release's worker-count sweep measures it again whenever a worker-cost input has changed since the last (RELEASING section 5c), against
one block fewer, one more and never (`bench/fallback_crossover.sh`). `bench/release_chain.py` will not start the release without those verdicts.
