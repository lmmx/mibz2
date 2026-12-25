# Evidence ledger

What the film depicts, where its figures come from, and where a picture is simpler than the program.
[`FIGURES.md`](FIGURES.md) lists every number on screen with its source; a test holds the pictures against it.

## The release

mibz2 **0.5.36**, commit `8915673701f3867c67e6155d46f53c3b4095dbf7`. Line numbers below are that commit's.
The other decoders were read as source: libbzip2 1.0.8 and lbzip2 2.5.

## The three texts

| | miniature | periodic text | real block |
|---|---|---|---|
| data | `a banana, a banana, a banana!!!!!!` | `bananabananabanana` | block 1 of `wikidata.bz2`, 899,931 rows |
| status | **illustrative** | **illustrative** | **genuine** |
| compressed by | libbzip2, for this film | libbzip2, for this film | the corpus's own encoder |
| a long run is | 3 rows or more | 3 rows or more | 17 rows or more, as shipped |
| does mibz2 build this map for it | no: its runs are too short, 33 for every 100 rows, and the map ends at 21 | no: with 17 as the limit every row would be kept | yes: `bwt::OpenCells` |
| used for | every step of the method | what happens to a cycle | every count, share and size |
| file | `fixtures/mini.json` | `fixtures/loop.json` | `fixtures/block.json` |

Blocks are counted from 0; block 0 of the corpus holds 13 bytes. Whenever a block's data are on screen, the corner of the
picture names the block. No speed, share or saving is ever quoted from the miniature.

`trace/check_fixtures.py` does not import the code that wrote the traces. Among its 1,747 comparisons: after **every** join,
every column's word and landing place equal the first return found by walking the ordinary table; texts and
checksums equal libbzip2's; the block's 19 counts equal its row in `research/cost-map/results/block-costs.tsv`, which
came from the instrumented decoder.

## The benchmarks

All on one machine, an Intel Core i9-10900K, under Linux. Nothing was measured for the film. `trace/make_bench.py`
recomputes each figure from the raw runs on the repository's `evidence` branch and checks the hash of each bundle.

| figure | version | what is timed | bundle |
|---|---|---|---|
| both readers at 1 to 20 threads, the workers they start, their memory and busy cores, the 1 : 5.5 of reading and working | 0.5.36 | from building the reader to its last byte, on 4 copies of the corpus already in memory; blocks lent, every byte hashed; threads pinned to cores up to ten, free beyond | `release-scaling/in-memory-20261224T140039Z` |
| `decode_parallel` on 1, 4 and 8 copies, before and after | 0.5.35; the commit whose `src/placed` became 0.5.36's | **the call alone** | `bench-contiguous-large-output-i9/20261223T235017Z-37026838bafb-batch-0000` |
| peak memory of `decode_parallel` | 0.5.36 | the process, compressed input included | `release-scaling/decode-parallel-20261224T142615Z` |
| in-memory reader at 1 to 4 threads, new against old | 0.5.36's and 0.5.35's routes | from building the reader to the last block lent | `par-fused-lowt-i9/run-20261224T032225Z` |
| streaming reader, new against old | 0.5.36 and 0.5.35 | the whole process, reading the file and hashing | `release-scaling/run-20261224T134153Z` |
| Gain: 7 to 11% faster, by thread count | 0.5.7 against 0.5.6: the release that brought the method, and the one before | the whole decode of one copy, ten paired rounds; one less than the ratio of the two versions' speeds | `release-scaling/run-20261119T203443Z` |
| page faults | 0.5.35, the same route | one call | `contended-first-touch/run-20261223T164557Z` |
| the wait for one row, 60 cycles | none: a memory probe | loads that each need the last one's answer, over 4 MiB, the other cores idle: 11.34 ns at 5.294 GHz | `distillate-i9/run-20261218T105848Z` |
| what one thread can read, 5.8 GB/s, and the shares of one thread's cycles | **0.5.33** | cycle counters around each stage | `research/cost-map/results/i9-stage-counters.json` |

The three 0.5.36 bundles named `release-scaling/` are the runs that the release's History records were made from:
`bench/release-in-memory/`, `bench/release-scaling/` and `bench/release-decode-parallel-x4/`, entries for 0.5.36. The
16 points of the film's two curves equal the in-memory record's.

Two clocks are never put on one axis. For the smallest file the project's own page gives 2.88 GB/s for `decode_parallel`
because it times the whole process; the film's 5.38 GB/s is the call alone, and says so.

The stage shares are 0.5.33's, the last published. Some kernels have changed since (the tour had eight walkers, not
twelve), so the film gives them as rounded groups, with the version beside them. All speeds are for one kind of data,
Wikidata JSON that packs 17.7 to 1; `docs/site/getting-started/which-api.md` has prose, several times slower.

## What is proved, and of what

The picture's join is the Lean model's step: `WordIET.step` in `research/lean-bwt/LeanBwt/Elimination.lean:162`. The
theorem behind the film's sentence is `step_represents` (`:935`): one step keeps the first-return map and the return word
of every row that is left. `FirstReturn.lean:116` defines the return and `:126` its word. That equal letters in
neighbouring rows move together is `lf_const_run_translate`, `BWT.lean:140`.

The proofs are about the model. That the shipped Rust performs exactly this step is tested, not proved; repeat
counts and checksums are outside the proofs. The film does not say otherwise.

## Where the picture is simpler than the program

| in the film | in the program |
|---|---|
| a ribbon takes 3 rows or more | 17 or more (`src/open.rs`, `LIMIT` 16). With that limit the miniature would keep every row |
| Arrange: the sorted rotations stand there as a square | bzip2 sorts the places where they start, four bytes each, and writes no rotation out. For the real block the square would hold 8.1 × 10¹¹ letters |
| Wait: one kind of walk | bzip2 and lbzip2 hold the next row of the text and walk forwards. mibz2's own walk of every row, the fallback, holds the row *before* and walks backwards from the ends of 512 parts, 32 at a time, which are then put in order (`src/bwt.rs:219-221, 490, 864-876, 1067-1090`) |
| Shorter, Words: an entry holds the next row and the letters themselves | it holds the next row and the number of a word; the words lie apart (`src/open/out_tail_tour.rs`) |
| Shorter: entries fall out of the list one after another | the list of the kept rows is built once, after the joins |
| "steps left" | the kept rows, and the rows that no join has taken yet |
| a kept row's own letter stands in the dock from the start | it is added last, when the words are sealed |
| words are towers of tiles that move | bytes on a tape; joining two words copies both to its end, and a word is a start and a length. Tape says so |
| each join finds its two ribbons at a glance | two queues for each letter, in one buffer that is reused |
| the text line at the top | not there: the decoder has no text until the tour. Return says so |
| the ordinary walk's step waits for memory | in the miniature nothing would: the wait belongs to a real block's 3.6 MB table |
| Loop: the ribbon that ends where it began is dropped | so it is, as a step of its own that copies nothing. The real block has none |
| Tape: a strip of its own | the unused end of the block's output buffer, at most 512 KiB. If the words do not fit, the same map is built with the same joins in another way (`src/open/endpoint/out_scratch_flat.rs`) |
| Tape: ten copies | the miniature has 14 joins. In the other four one of the two words is empty: nothing is copied, and the other word stays where it is. In the real block 7,334 of the 11,215 joins copy |
| Tape: a word is a start and a length on the tape | until the words are sealed, each with its row's own letter. Then one of up to 16 bytes gets a slot of 16, and a longer one goes into a buffer of its own, where equal ones are shared |
| Tape: the real block shrinks | all 11,215 joins are replayed; the picture shows 240 of the states between them |
| Tape: the choice by runs for every 100 rows | the decoder's rule, with two conditions left out: no block of more than 900,000 rows, and, between 10 and 21, no more than 16,384 long runs. "Few enough" rows are at most 27 in 100, and at most 256,000. The block has 5.7 runs for every 100 rows, and 6.3 as the decoder counts them, a run once for every 127 rows. Prose has about 14, but would keep 42 rows in 100 (`src/open.rs:2205-2216`). Below 1.6 the ordinary walk is a safeguard, not a gain: on four periodic texts the map was faster there, and on one other it took three times as long (`frontier/deltas/2026-11-30-explore-post-lanes-crossover.md`) |
| Work: 320 letters, "stored once" | its 161 kept rows are neighbours, so they share one word from the start. Other long words are shared through a table of 1,024 places, which can miss one |
| Tour: twelve walkers fill 96 parts, which lie in the order of the text | that order is known only when the last part is done (`trace_cycle`). The walkers write numbers of words, two bytes each; the words themselves are written afterwards (`src/open/out_tail_tour.rs`) |
| Tour: twelve walkers | twelve where the number of a kept row takes 17 or 18 bits, as in this block; eight otherwise |
| Tour: a walker that is done waits for the round to end | it does, and its turns still load: 118,656 turns for 89,874 hops. After the first two turns the picture runs faster than it could be followed, and is no measurement |
| Settle: words are copied, then the counts opened, then the checksum taken | the parallel decoder does all three on 8 KiB at a time, on the same core (`PageSettlement`). A word of 17 bytes or more is copied at its own length |
| Settle: 33 steps end together with 14 joins and six hops | counts, not times. Every wait is drawn equally long, and the joins as high as they have rows |
| Lanes: one curve for a stream | two methods. With one to three threads the workers use the older `Cells`, without this map, and `OpenCells` from four on (`src/parallel.rs`: `lazy`, `open_at_full_count`). The chart says so |
| Lanes: a queue with one reader and equal blocks | a simulation with the measured ratio 1 : 5.5. The real file also has 198 very small blocks in each copy. Handing over costs nothing here, and the threads that read the file and take the text are not drawn; nor, in memory, is the search for the marks between blocks |
| Lanes: "0.5.36: unchanged", beside a curve | measured on one copy read from a file, ten threads: 0.9994 of the old time. The curve is of four copies in memory. That reader's code did not change |
| Lanes: new pages, 204,786 and a few thousand | counted in two runs over four copies: ten threads for the large result, four for the reader |
| Lanes: both versions at eight copies, on one clock | the two total times are measured. When 0.5.35 reached its limit is not; it is drawn as if it had kept its pace of four copies |
