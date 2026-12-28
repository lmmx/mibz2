# The ordinary route: a front by windows, one question, a table by rows, a list of runs

The shipped decoder with four changes to the way that text and binaries take behind the Huffman stage, priced alone and together in marked copies (`../windows`, `../ordinary`, `../prices/T-in-one-decoder.md`) and here one patch. Forecast and rules: `../prices/V-ordinary-candidate.md`.

    python3 make.py TO                   writes the source tree; --marks: with marks for the tracer, for prices only
    python3 make.py --patches            patches/ordinary.patch and patches/digests.json (the tree's digest names the candidate)
    bash take.sh TREE                    the sources back from a tree that was worked on
    python3 tests/faults.py TREE WORK    planted faults: each must fail a unit test
    bash tests/shipped_held.sh TREE WORK the bounds in `worker_tests.rs`, from the shipped decoder
    bash tests/api.sh ..                 every public way to decode, two trees
    tests/orders, tests/highest.py       files of made blocks in any order; peaks at several workers
    sh price.sh WORK NAME CORPUS A B     a block's price, by stage

| new file | what | instead of | taken when |
|---|---|---|---|
| `src/runs/windows.rs` | a block's run records, 64 literals to a window, 32 windows side by side | `front_avx2_u8` | AVX2, BMI1, BMI2, LZCNT, POPCNT; some 27,000 symbols or more; a sound block. All else goes to the shipped front from its start, which gives the error too; but a block that this front has seen to be too long is only counted for which error comes first (`too_long` in `src/runs.rs`) |
| `src/open/count.rs`, `Asked` in `src/open.rs` | whether the open kernel may take the block: counted by vectors, asked once, handed on | up to three scans or first passes | AVX2; where the count cannot say it, the scan or the pass does, as before |
| `src/runs/by_rows.rs` | the inverse's table, eight rows a step | `fill_avx2_trusted` | 4,096 to 2^20 rows, a record for 12 rows or fewer |
| `src/rle/listed.rs` | RLE1's runs from a list of places | `find_runs_avx2` | AVX2, POPCNT |

Off x86-64, under Miri and without the features the shipped code runs.

## Memory

One worker:

- The front's `State` (106 kB) is not allocated. It lies in the free end of the block's own symbol buffer: 900,100 bytes whatever the level, at most 675,000 of them symbols on this route. Nothing is given back because nothing is taken, also when a block is refused or panics.
- A block that the new front takes makes no bitmaps (up to 169 kB). The records' buffer has 160 records more than shipped's, 320 bytes.
- Buffers that the pool's worker fills to a size known before are asked for exactly, and a smaller one is given back first (`runs::room`): a buffer is as large as its largest block, in whatever order the blocks came, and nothing is copied. What still doubles (the open kernel's strips, the list of runs) grows in the shipped steps.
- The table is walked into 512 segments, and how long each is hangs on the block. Shipped doubles the buffer of a long one and keeps it, and the next block has its long ones at other places. Here such a buffer grows by a quarter, and behind the walk it is given back to the room that all have at first, two mean segments (`SegScratch::give_back`): what rests is as large as the rows ask, and no more. Before this a file could be made that put one worker 14.9% above shipped, because a table that was made anew lost the grown buffers and grew them again.
- A growing buffer is counted here with the difference, as in every figure of these files. With an allocator that holds the old and the new one together while it copies, the worst file known is +10.5% above shipped (before: +11.1%): the records no longer grow so, but the list of runs doubles at another block than in shipped.

So the attempt of one worker peaks at most 104 bytes above the shipped one, on 1,558 files (808 at hand, those of all reviewers among them, and 750 of made blocks), and on average 3.3% below it on the first and 6.3% on the second (`results/memory-1.txt`).

Several workers. Shipped keeps a table (4 bytes a row), its walk's buffers and the records for each worker that has ever met a block that wants them. A faster decoder is done in another order, another worker meets the block, and there is one more such set: up to +54% on sound files. The cause is the keeping, so that is what was changed (`Pool::kept`, `fit`, `change`):

- What a worker inverts with rests in the pool while it inverts nothing. Before a buffer is written to, one that is too small is changed for the largest at rest that is larger than it and at most a 32nd part larger than the block needs.
- **Only what has one size, known before it is written to, changes places**: the bytes of a block, the table with the buffers it is walked into, the records. Each of them is then, in the same order of turns, at most by that 32nd part larger than if every worker had kept its own. What lies beside the bytes, the list of runs and the open kernel's program, is as large as other blocks made it, and stays. As the reviewers had it both went along: the list was left behind and made again (+33% at 2 workers), and so were the walk's grown buffers (+26%), which now have no size of their own at rest.
- Once a block is refused nobody makes a table or records any more: `failed` is looked at where they are asked for, and not only before a block is begun.

The reader and `decode_parallel` (`src/parallel.rs`, `src/read.rs`) are not the pool. There every worker keeps its own, as in shipped, and what a faster front does is to bring the first tables nearer to the start of the input:

- The input came in chunks of 4 MiB, and a second one was asked for before it was known that nothing more comes. Now a chunk is asked for once its first byte is there, and the input's last one is cut to its bytes before it is handed on.
- A worker that refuses a block says so (`Shared::refused`), and nothing is made for a block behind it: neither when it is begun nor when its rows are known and its table would be next. The blocks before it are read as before, as the error that comes first in the file is the one that is told.

Resident memory is a matter of its own (measured before the walk's buffers and the reader were changed), as shipped's symbol buffer has pages that it never touches and the `State` lies in them: 27 a worker as first built; the lists of long runs, 16 of them, are no longer zeroed and seldom reached, so 11 or 12 are left. In a program for each decoder, on 132 plain files of 20 kB to 4 MB with one worker, a process's highest is now 1.1% above shipped's by the reader and 0.6% below by the pool (as first built +2.6 and +2.4%). Of that the decoder's own memory is 34 to 41 kB less than shipped's on average, and the program's file, whose code and tables are 72 kB longer, up to 176 kB more. At ten workers level 1 files are at +1.8% (+4.2%), and 5 of 44 small ones still above +5%, by some 250 kB of 4 MB, half of it the program's file.

## Prices and checks

Thousands of cycles for a full block, front to finish, by the core model: **text 11 10,419 to 7,506, cargo 11 16,224 to 8,717** (with 90 cycles for a miss in the second level 13,214 to 10,457 and 19,066 to @@CARGO90@@). Of that the growth by a quarter and the giving back are 64 and 85: before them it was 7,442 and 8,632. Priced before the pool was changed, with the same kernels on their path: Wikidata 11 3,068 to 3,064, h06 11 5,334 to 5,336 (`results/prices.txt`).

No difference from shipped in bytes, errors and their places: 697 files at 1, 2, 4 and 10 workers, 750 of made blocks, 3,000 damaged copies, every public way to decode, and all buffers between closed pages; the memory checker finds nothing (`results/exact.txt`). 383 unit tests and the crate's others; 92 planted faults, each noticed (`results/faults.txt`). Rust 1.80, frame pointers, opt-level 0, no default features, two copies in one program with fat LTO; x32 and aarch64 build, with the shipped front.

## Open

- **At several workers no pool with a queue is below shipped in every schedule.** In the same order of turns this decoder holds at most 224 bytes more, in 14,800 orders of 107 files at 2, 4 and 10 workers, the reviewers' files among them, and the highest that a file comes to is 14% lower on average. But a faster worker comes to the next block earlier, and a file can be laid out so that two of its blocks then meet that did not in shipped, as a slower machine would have them meet in shipped too. A model of the pool as it was before the lists and the walks were seen to, searching for the worst file, found +60 to 80% for files of a few blocks laid out by the microsecond, as it did for the pool before that (+74 to 86%). To be free of that too, a table would have to be waited for, which costs time; not done.
- By the clock, 31 runs of each file that was above in a first look at 1,558: @@CLOCK@@ In that procedure a file of a few kB or one that is refused tells little: how many threads have woken in 0.2 ms decides (`results/memory-n.txt`).
- **`decode_parallel` at 2 workers on one refused file, `refused-par` of the reviewers, is still above: @@PAR@@.** Its second block is too long and takes the column's front, as in shipped, which knows that only at the block's end; the third is read by the faster front, has its rows first, and makes its table. Nothing can tell that worker that the block before it will be refused. Only waiting for the rows of all blocks before could, and sound files would pay for it. Whether refused files are judged by this route too is for the owner to say.
- The pipelined readers (`parallel_pipelined`, the teams) and the service hub have neither of the two changes to the reader's workers. They are as shipped, with the faster fronts.
- A refused file is read again by the stream decoder, whose peak has a few heights in both programs, with one worker too, and which it comes to changes from run to run. The attempt and that decoder are counted apart, as `../prices/Q-fused-build.md` has it. By the whole decode alone, one worker, three runs: none of 808 files is above +5%, and one of 750 made ones, order-5-79 (@@WHOLE@@).
- An allocator that copies when a buffer grows, counted with both: +10.5% at the worst, see above.
- Not run: the meter's sample of Wikidata and h06, any clock, and a build of the Python module (its binding crate is not at hand). `src/python.rs` and all that it calls by name are as they were.
