# 2 KiB frames that a call's workers share

**It ran on the i9 on 27 December 2026: 9.4 ms faster on x4, 7.5%, but two small guards lost, so the frozen rule returned #3987 (`../i9-frame-pool/`). The price below was far too low.**

**State before that run: survives, priced at 1.4 ms of the 126 ms x4 call (-0.3 to +3.2), and has not run on the i9.** `PROPOSAL.md` is the frozen
comparison it would need. Nothing is queued and nothing here is a production change.

A block's rank queues and later its page tape are lists of 2 KiB pieces. In stock each worker owns the first and each planned block the second, so ten workers keep twenty or more
large buffers and few of their lines stay in the shared cache. Here both are lists of frames from one slab a call makes. A stage that finishes reading gives its frames back, and the
next to start gets the ones that died last. This sits on the stage pools of `../proto/` (v2), which lend the whole buffers of the other stages.

`frames-with-pointers.patch` applies to `29ce1ebc` with `patch -p1` and is the whole change, pools included. `compose/frames-on-h81.patch` and `compose/frames-on-b2v9.patch` do the same with a
constructor of #4111. #4111 landed H81 on 27 December, and `compose/frames-on-master-d7c4a073.patch` is the same build as a change to that master. `stage-pools-and-frames.patch` is the build the first five checks read. It is superseded: it made store pointers from integers.

## Invariants

- **Ownership.** `Slab` owns the bytes. `Slab::frames` cuts them once with `chunks_exact_mut`, so a frame is a `&mut [u8; 2048]` that can only be moved. At any moment it is in the
  stock, in one worker's `Lent`, or in one planned block's `Buffer::tape`. No frame has a number, and none is copied.
- **Lifetime.** `'f` is the borrow of the slab. An attempt makes the slab before its decoders, buffers and plans, so it drops after them, and the compiler checks it.
- **Lend and return.** Every exchange is one short critical section on one mutex, never nested in another. A stage asks for as many frames as it can need before it writes, and gets all or
  none. What it did not fill goes back.
- **Contents.** A frame arrives as another block left it, and each stage writes what it later reads. For the tape this is memory safety and not only output, for the speller does not check
  codes: the frames a capture filled stay in `Buffer::tape`, in order, with their program, until `finish_in` returns.
- **Growth across epochs.** When the destination has to grow, the threads join and new ones start. Plans that wait keep their frames through it. The slab is not remade.
- **Cancellation.** A worker that refuses, fails or panics may drop frames it holds. They are lost to the call and never lent twice. The pool is marked failed, no buffer is
  used after that, and the threads are joined before the slab is freed.
- **Shortage.** The slab has room for the queues of every worker and the codes of every block that can be planned at once. If it cannot be reserved, or falls short, the stage uses the buffers stock uses. Time
  changes and output does not. Files here never came up short for codes (0 of 18,579 blocks). A reviewer made blocks that keep over 27% of their rows and got 1 to 3 of 60 declined, so it can happen. A test forces it.
- **Deallocation.** One `Vec`, freed once by the calling thread when the attempt returns, on success or failure.
- **Unsafe.** The front's 16-rank store goes through the chunk's own pointer, with the old numeric bound. The pointers live in `Seats<'a>`, which borrows the frames for as long as it exists, so
  the compiler and not a comment keeps every other access away while the front writes. No integer becomes a pointer. The page tape is the second surface: the speller is safe Rust that trusts its codes, so the order
  and ownership of `Buffer::tape` between capture and finish carry memory safety. An independent reviewer restated the argument, traced both and found no break
  (`../waves/calibration-checks.json`). Four mutations of the front: three caught, one equivalent. It is not the B5 review an adoption needs.

## Stop lines, set before the first build

| line | result |
|---|---|
| at most 30,000 instructions a block over v2 | **passes**: +5,647 (10,422,631 to 10,428,278). The superseded build had +12,870. A first version of the pointers had +49,589 and one of the checker's +370,000: the cure was cursors and ends in one array, so that one index does for both |
| at least 4,000 fewer faults than v2 on a first x4 call | **passes on this VM**: 4,984 +- 179. About 4,000 to 4,300 is expected of ten real cores, which is close to the line |
| fewer memory reads than v2 in all nine replay cells | **passes, narrowly and with a caveat.** With the pool modelled as built, three cells of nine came out the wrong way (+102, +168, +51). They rest on one block that the front declines, replayed four times too often; without it every cell is negative, mean -1,116. Four of nine are under the campaign's own 1,000-line rule |
| no x4 block refused for want of frames | **passes** |
| no `unsafe` beyond restating the front's store bound | **passes** with `Seats`. It failed with exposed addresses, and the reviewer held that bare pointers still added a duty for the caller |

## What it does

| | stock | parked #3987, ported | frames |
|---|--:|--:|--:|
| faults beyond the output, first x4 call, less stock | | -5,061 +- 61 | -5,749 +- 82 (final build; -5,996 +- 78 when paired with #3987) |
| scratch lines read from memory a block (nine cells, mean) | 14,551 | 15,459 | 9,086 idealised, about 9,800 as built |
| page tape filled before use | 184 MB a call | 26 MB | 13 MB |
| peak resident memory, x4 | | | about 23 MB less |

- **The residency cliff.** In simulation the frames read about a third fewer scratch lines than stock at ten workers, in every cell. The stage pools give most of it. The frames
  add about 1,100 a block, or 490 if the declined block is left in. The i9 has contradicted this same replay once, on A2, by 1,200 to 1,850 lines a block. That is more than the frames' own
  margin over the pools, so only the memory controller can settle it. At four workers there is no cliff and nothing is gained.
- **Overlap with #3987.** It takes 84% of the pages by a much smaller change, and 87% on today's master (-4,949 +- 77 against -5,662 +- 69, paired). The pool differs by the cache lines it saves, and by 700 to 935 pages.
  #3987 also runs fewer instructions: 10,135,529 a block on master, against 10,178,999 for master and 10,189,086 for the pool.
  The record of wave 3 said "up to about 1,400 of the pages are parked #3987's". That was wrong.
- **It drops the page tape's fill, as A2 did**, and A2 made x4 0.56 ms slower on the i9 with 172 MB more reads. Why is about 90% known for at most 111 MB of it and unknown for
  the rest (`../TRAFFIC.md`). The pool must show the opposite sign at the memory controller before any time counts.
- **With the constructors.** On b2v9 and on H81 it has the same effect as on stock: H81 10,178,999 to 10,189,192 instructions a block, b2v9 10,237,041 to 10,247,078. Faults on H81: -5,702 +- 60. LB64 stopped on the i9 (`../i9-4111/`). Its build with
  the pool is kept, and closed with it.
- **Distinct text.** A 60-block window, all full blocks, same replay: 32,059 scratch lines a block for stock and 14,890 for the frames, fewer in all nine cells. Links and queues are
  larger there, so ten private copies overflow further. Page faults gain less: -2,760 +- 498 on stock and -859 +- 587 on H81 for a first call of 500 blocks, -4,450 and -5,592 for a second. It is not
  priced: a replay that the i9 contradicted on Wikidata has never been checked on this text.
- **The new front end.** On paper what it hands over fits what the pool lends. The two have not been built together.
- **One worker, this VM, paired, not evidence about the i9:** x4 -0.95 +- 0.30% on stock and -1.14 +- 0.34 on H81; distinct text -1.60 +- 0.49 and -1.14 +- 0.33.

## Price, x4, ten workers

| part | ms |
|---|--:|
| 4,800 pages at 0.24 us | +1.03 |
| 3,340 lines a block, A2's unexplained reads already taken off | about +1.0 |
| the tape's fill no longer done | about +0.4 |
| locks, instructions, translation misses, recycled pages | -0.5 |
| **sum** | **1.9 (1.1 to 2.9)** |
| **after an allowance for how count forecasts missed on the i9** | **1.4 (-0.3 to +3.2)** |

More than 0.5 ms has a chance of about 0.8. These are model figures. On either constructor it is the same within the error. LB64's loss was a cost of memory footprint (`../i9-4111/`), which this
reduces. That is not added: one reviewer would put 2.7 ms on the pages alone from it, the other finds no price list that explains it.

## Exact and safe

- Library tests, final source: 358 pass, 0 fail, 7 ignored; on H81, 360. The 32-byte-aligned build (358) and the ignored x4 test (932 programs, 838,800,784 bytes) passed on the source before `Seats`, which
  compiles to the same instruction count, 10,428,278 a block.
- Miri with AVX2 on: the eight tests of the front, the frames and the framed finish, under tree borrows and under stacked borrows, both with strict provenance.
  **Correction:** earlier Miri runs of the front recorded here proved nothing. AVX2 was off, so its tests returned at once. The frames test now fails if built for AVX2 and the front is off, and its name matches
  the filter of the repository's AVX2 job, which it did not.
- Output equals stock's on 17 files at 1, 4 and 10 workers, two calls, alone and on b2v9.
- First build, independent check: 46,296 comparisons with foul frames, forced shortage, panics and re-checksummed damage, no difference. Pointer build, same harness: 3,936 more, on stock and on H81.
- Address-space limits: at 700 to 880 MB stock aborts on x1 and the pool completes. **Corrected 27 December:** limits where it does worse exist. The smallest that completes rises by about the frame slab (4.6 MB for one worker, 12 to 14 MB for ten on a 4.5 MB file), and just below it the pool aborts where stock completes (`waves/frame-pool-i9-review-24a1d05c.json`).

## Restart

`checks/` has each checker's scripts and `../waves/frames-checks.json` their returns, the decision last. `count/`, `faults.py`, `stress/` reproduce the counts. The replay of the pool as built is `checks/replay/r7.c`.
