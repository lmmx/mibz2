# Minimum prefix groups, built: exact, and twelve times Open

**STOP.** This is the first executable decoder for the minimum variable-length prefix groups of
[#4020](https://github.com/lmmx/mibz2/pull/4020) (`run-text-fold`, METHODS.md §O and §P). It goes from
the maximal L runs and origPtr to the pre-RLE1 bytes. It is exact on all 233 Open Wikidata blocks and on
195,592 small columns. On one core of this VM it takes **12.36 times** as long as Open's `invert_runs` on
the same blocks (paired median of 10 rounds, range 11.87 to 13.21). The rule frozen in [PLAN.md](PLAN.md)
before any timing stops anything above 0.95. The one permitted rescue was not spent, because the floor
below rules out every implementation of this representation, not just this one.

No `src/`, queue, default or release change. No i9 request.

## What was built

[src/pg.rs](src/pg.rs), safe Rust, about 600 lines; cells from #4020's own [lift](src/lift.rs) (its
minimum sweep only, λ = 8).

1. **Contacts.** One merge of the maximal L runs against the cells.
2. **Links and forest.** Each cell's predicted contacts must map in order onto one F interval inside one
   cell. That cell is its link. A least-mass link is cut on every cell cycle. Then a topological order
   and heights.
3. **Dense terminal ids.** A rank bitmap over F rows: a row is terminal unless a live image covers it,
   and origPtr's image is always terminal. Terminal F rows are numbered in F order. Units of one item
   stay consecutive in this numbering.
4. **The ordered queue.** Cells go from sources to sinks. A cell's queue is its parents' outgoing spans in
   F order, with its own origins in the gaps. Zipping it against the cell's contacts either passes units
   to a new outgoing span (a live contact) or ends them (a terminal). The unit ending at L row `s + e`
   becomes the next visit of the terminal at F row `t + e`. It must first spell
   `height(origin) - height(cell)` letters of its origin's book.
5. **Book and commands.** Each origin's path letters, reversed, as long as its longest request. Every
   dense id gets one command: the next id with the terminal letter in one `u32`, and a book offset and
   length in one `u64`.
6. **Walk.** Eight interleaved lanes from 32 rulers spaced evenly over the dense ids, each lane writing
   to its own scratch, then one ordered copy into the output. A single walk straight into the output
   is also built and checked.

The reference reader in #4020 makes two lookups per visit: a part by L row, then a terminal by origin.
[Fusion.lean](Fusion.lean) proves that one command per origin emits the same letters step for step. The
command needs the next origin, the terminal letter, and the word of the part that produced this
origin. That store is well defined because each origin is consumed once. It also proves that segments
cut at rulers and joined in order rebuild the walk. It is core Lean, checked with warnings as errors.

## Exactness

| check | result |
|---|---|
| every binary column through length 10, ternary through 6, every origPtr, λ in {1, 2, 4, 8}, both walks, against the plain inverse | 195,592 equal, including non-primitive and multi-cycle columns |
| 233 Open blocks of `corpora/wikidata.bz2`, both walks, against Open's `invert_runs` byte for byte | 233 equal |
| the same, after RLE1, against each block's CRC | 233 equal |

The counts also reproduce #4020's census exactly. It reported 4,882,688 cells, 18,897,130 contacts,
17,633,145 terminal visits and an 18,624,680-byte book, and this decoder gets the same numbers.

## Counts (233 blocks, 209,697,662 rows)

| | P (this decoder) | Open |
|---|---:|---:|
| visits | 17,633,145 | 26,567,581 |
| groups (cells / bands) | 4,882,688 | 827,858 |
| contacts / strips | 18,897,130 | 755,021 |
| terminal pieces | 12,036,556 | |
| queue items moved | 52,346,224 | |
| book / dictionary bytes | 18,624,680 | |
| longest word | 8,786 | |

P makes 34% fewer visits. To do it, it needs 5.9 times as many groups as Open has bands. A terminal piece
averages 1.46 rows, against about 32 rows in an Open band. So the command table is written in fragments
about a row and a half long, at addresses set by the forest order. Open's wiring copies each band's queue
slice sequentially.

## Time (one VM core, 233 blocks, ms)

Intel Xeon @ 2.30 GHz, 4 vCPU shared VM, Rust 1.99.1, release, default target. Instrumented single pass
([results/phases.txt](results/phases.txt), [results/phases-v1.txt](results/phases-v1.txt)).

| phase | ms | per unit |
|---|---:|---|
| choose (#4020's DP) | 176 | 11.6 ns a run |
| lift, minimum sweep | 371 | |
| cut sort and labels | 59 | |
| contacts | 114 | 6.0 ns a contact |
| links, cycles, order, parents | 361 | 74 ns a cell |
| bitmap and ranks | 42 | |
| **ordered queue, with command writes** | **1,040** | **55.1 ns a contact**, 19.9 a queue item |
| book | 72 | |
| word offsets | 38 | |
| walk, eight lanes, with copy | 212 | 12.0 ns a visit, 36 of it the copy |
| **P total** | **2,497** | |
| Open `invert_runs` (same pass) | 167 | 0.80 ns a row |

Paired: [results/paired-v1.csv](results/paired-v1.csv), 11 rounds, first discarded, block order alternated.
The median P/Open is **12.36**. Open alone measured 139 to 167 ms across runs, and 174 to 239 ms when
interleaved with P, whose scratch evicts its caches.

## Against #4020's prices

#4020 forecast P with a 7.40 ns contact price for the queue. At 3.46 ns it would have made its 20 ms
gate. This queue, including the command writes it must do, measures 55 ns a contact. #4020's model
counted contacts. It did not count the 2.77 queue items moved per contact, or the scattered command
writes of 1.46-row pieces. Its choose and lift are priced at 28.1 x1 core ms, and its own reference code
takes 606 ms here. These are VM prices, and their transfer to the i9 is unmeasured. But the gap is a
factor of 7 to 20, not a few percent.

## Why no implementation passes

Grant P everything except the walk, and price the walk at Open's own cost per visit. Chase and spelling
are about 40% of Open's span (`research/cost-map/results/stage-times-vm.tsv`), so about 2.3 ns a visit
on this VM. Then 17.6 M visits cost about 41 ms. To reach the 0.95 rule against Open's 139 to 167 ms, P
would have about 90 to 118 ms for everything before the walk.

The work counted above comes to about 133 M elementary operations: 15.1 M runs, 18.9 M contacts,
4.9 M cells, 52.3 M queue items, 12.0 M terminal pieces, 12.3 M parts and 17.6 M commands. That leaves
0.7 to 0.9 ns, about two cycles, for each. Many of them are data-dependent branches or scattered writes.
Open's constructor does a third as many counted operations (16.3 M records, 2.67 M steps, 0.83 M bands
and 26.6 M wired rows) at about 2 ns each on this VM (an estimate from the same stage shares). P would
need to be about 2.5 times as efficient per operation as Open's tuned constructor while doing about
three times the work. Its minimality is in cells for fixed predictions. Cells are the expensive unit, and
P has six times as many as Open.

## What would reopen it

A representation with P's visit count and Open-like group sizes: some 20 rows or more a group, so that
commands are written in sequential runs. Or a constructor that builds cells and commands for under one
nanosecond each. Neither is known.

## Reproduce

```sh
# from the repository root, with corpora/wikidata.bz2 built by bench/wikidata.py (SHA-256 checked)
bash research/composition-probes/prefix-group-decoder/replay.sh
```

It builds with `--features moonshot`, which only makes `Runs::records` public, so Open is compiled as
shipped. It runs the small suite, the 233-block check, the phases and the paired timing, then checks the
Lean file. Code pin: master 37155579 plus this directory.
