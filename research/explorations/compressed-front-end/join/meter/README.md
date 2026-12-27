# The meter: the same figures for every arm

`J-protocol.md` (in `../../prices`) says what is to be known about an arm: counts over whole files, a price by the core model on a sample of
pairs, and bytes. This makes them, from an arm's source tree, by the same steps whatever the arm.

```sh
join/meter/meter.sh ARM SOURCE all                 # everything
join/meter/meter.sh ARM SOURCE wikidata counts     # one set, one kind: check, counts, model, bytes
python3 join/meter/sum.py                          # the tables, from every arm in join/results
```

`ARM` is the name the results go by (`S`, `J`, `J1`, `B`, `L`, `JB`, `JL`; `S2` is stock built again in another directory). `SOURCE` is read only.
A run can be stopped and started again with the same line: each piece of work adds its rows to `../results/ARM/KIND.tsv` in one go and is then
left out. `JOBS` pieces run at once (2). Results of another source under the same name are refused by its digest.

It needs Valgrind 3.22 with its static libraries (Debian's package has them), the corpora, `target/cfe/*.blocks` and `target/cfe-join/in/h06.bz2`.

## One worker of the production pool

Every count and every price is of `Pool::worker`, run by `Decode::epoch` with one worker: it asks the pool for work, plans, publishes, finishes. So an
arm that plans two blocks at once is measured doing that, with what waits and what is copied, and nothing here knows which kind of arm it has.

`mark.py` copies the arm and adds:

- a guard at the top of each function that is a stage (`stages.tsv`): the stage lasts until the function returns, then the one before it goes on.
  What is under no guard is the pool's: its locks, buffers handed on, the plan's own glue. An arm with a new stage function needs a row
  there (or in `stages/ARM.tsv`, or a comment `// stage: NAME` above the function); without one its cost shows up under `pool`.
- a call in `Pool::take`, after the lock. Where the next block to plan is the next one to write, one worker holds nothing. There, and only there, a
  count begins and ends. A range that does not begin or end so is an error and not a figure.
- a program that calls the pool on a list of blocks.

| stage | from | to |
|---|---|---|
| huffman | a block's first bit | its symbols: header, selectors, tables, lookups |
| front | the symbols | rank queues and strips, or run records, or the plain column |
| constructor | the strips | nodes, elimination, seal; for the ordinary route its first pass and links too |
| wiring | the queues | the link table |
| edit | the links | the RLE1 edit of the words; LB64's order of the words and its seeds |
| walk | the links | the page tape (the chase) |
| inverse | | the ordinary inverse BWT and its RLE1 plan, where Open does not take the block |
| finish | the tape | spelled bytes and the CRC |
| pool | | everything else |

The scan for block magics before the pool and the check of the chain after it are not in the figures; they are the same in every arm.

The marks cost nothing that matters: the first 24 MB of Wikidata through the decoder's own entry, in builds with and without them,
differ by 0.009% in instructions and 0.1% in mispredicts (`rust/meter_plain.rs`).

## Counts

Callgrind with the settings of the b2v9/LB64 comparison (`lab/count.sh` there): L1 32 KiB, 8 ways; last level 256 KiB, 8 ways; its branch
predictor. Again with a last level of 2 MiB, 16 ways. A mark is a request to Callgrind to dump the counts since the last one, so a stage has what
was counted while it ran, inlined or not. `U` in the tables is that comparison's weighting.

Wikidata and h06 are whole files in four parts. A part begins at a full block of an even number and after two pairs of warm-up that are not
counted; it is given all blocks to the file's end, so only the last part ends as a file does. Two parts against the same blocks in one go: +0.05% of `U`
(`check-split.sh`), a buffer's first growth. The guards are ranges of full blocks, or whole if small (`plan.py`).

Callgrind counts each byte of a `rep movsb` or `rep stosb` as an instruction. The library's large copies are made of them.

A dump has two lines of sums, `summary` (what was counted) and `totals` (what was given to functions). They should agree. Where a function
has masked stores (`vpmaskmovd`, in b2v9's and LB64's wiring) Callgrind 3.22 books their lanes as instructions and misses of instructions, and
only `summary` is right: `totals` had 0.3 million first-level instruction misses in b2v9's wiring of Wikidata that never happened.
`stages_of.py` reads `summary`, as the comparison's `score.py` does; so must anything that reads such a file by function or by address.

## Model

The simulator of `../../sim` by its present rules, on the pairs of `../sample.json`: the pair before as warm-up (`WARM=3`: three pairs, into another `RESULTS`; needed where the page speller is in, see `prices/J-result.md`), then both blocks from first bit
to last byte. The tiny blocks between full ones are left out.

`tracer/steps.c` is a small Valgrind tool that writes what lackey prints, in binary and only between the marks: 38 million instructions in about
five seconds of processor time, where lackey takes minutes. On a block's 12.5 million it gives the same instructions in the same order and the same addresses, but for three constant
shifts of the stack and the heap, which come from the environment (`diff-trace.py`). A trace over 200 million instructions is an error, never cut.

`price/make.py` copies the simulator and adds columns: bytes brought into the second level, dirty bytes that leave it, bytes moved by `rep`.
Its cycles, slots, mispredicts and misses are the same as `sim`'s on the same trace.

What the model leaves out: other cores, the shared cache's queueing and size (whatever misses the second level costs 55 cycles, however old it is), memory,
4 KiB aliasing, wrong-path work, the first touch of pages (the destination's above all), and system calls. Written lines that leave the
second level are counted and cost nothing.

## Null arms

The simulators are deterministic: the same program with its stack and code in the same places gives the same counts and the same cycles. Stock built
again in another directory (`S2`) comes out with every function at the same address, so it differs from `S` by next to nothing and says little.
Two more nulls say what an arm must beat:

- `SP`, `SP2`: stock with its functions in another order, by the linker's seed 1 or 2, and no instruction compiled differently (`placed.sh`).
- `check-shift.sh S`: stock with its stack moved, by a filler in the environment. Its output is kept in `../results/shift.txt`.

`../results/null.txt` has them all, by stage. A single pair moves by up to ten thousand cycles a block from either; means over a set's pairs by about four.

## Bytes

`rust/meter_bytes.rs`, in a build without marks: a counting allocator round one call. `direct` is the contiguous attempt with 1, 4 and 10
workers; `public` is `decode_parallel` where the machine is said to be ten cores of two threads. Below ten threads that takes the stream
decoder, which the join does not touch. Peaks vary with the workers' timing: five runs, given as median and range.
