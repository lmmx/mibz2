# One lane's memory: broken as well, why, and the repair, frozen before it is built (27 December, 06:09 UTC)

## What a reader found

`N-memory-forecast.md` calls one lane at most +4.4% on 82 files at one worker. An independent reader took 3,508 ordinary files of this machine at five levels, and made some 1,900: **53 ordinary files are above +5%**, all at level 1 (most: `gong.wav` +5.9%), and files made for it reach +78%.
Seen again here to the kilobyte. So by the frozen rule (*any* input) one lane as it lies is stopped too. The earlier figure was right for its files and wrong as a claim.

The causes, by a list of the live allocations at the peak:

| cause | bytes | |
|---|---:|---|
| the symbol buffer doubles | up to 0.9 MB | a lane sizes its buffer for its block; the shipped reader then calls `reserve(900,100)` on it, and `Vec` grows by doubling. **Plain bzip2 output does it: one dense block and a tiny one with all 256 values, level 9, +13.1%** (8.87 to 10.04 MB) |
| the dense front's strips double | 0.07 to 0.64 MB | it asks for 1,538 entries more than the shipped front has reserved on the same list |
| tables and state of the lanes and the front | 0.12 MB a worker | fixed |
| the list of selector runs | 8 bytes a selector | up to 0.14 MB, also for a small block whose header says 18,002 |

The first two are plain defects: memory that nobody uses.

## The repair (what is held; nothing that decodes)

1. **The shipped reader, where the joined route calls it, takes room for the symbols that the block's own selectors allow**, exactly, and not 900,100 bytes for every block. Its writes are ordinary checked appends, so a wrong size could cost time and no more. The other routes keep what they have.
2. **A lane's list and room are held to what the block can hold**: at most (rows of its level + 1) / 50 groups, and at most a symbol a bit up to the next candidate. A header that says more is read by the slower loop that already passes over selectors in excess; a block that then runs out of groups goes to the shipped reader, which judges it.
3. The strips are reserved exactly.

## Forecast

With G groups of 50 symbols in the largest block, one lane holds at most 122 kB + 8 G more than shipped, and 900 kB - 50 G less. That is above 0 only from some 670,000 symbols a block on, where shipped holds 5.6 MB and more.

| one worker | now | forecast |
|---|---:|---:|
| ordinary files, level 1 (`gong.wav` and the 52 others) | +5.0 to +5.9% | below 0: some 700 kB of 2.3 MB less |
| dense and a tiny one with all values, level 9 | +13.1% | **+2.5 to +3.2%, the most there is** |
| the same, levels 8 and 7 | +11.8%, +10.2% | +1 to +2.5%, 0 to +1.5% |
| 17,990 selectors declared, level 1 | +77.8% | at most 0% |
| all 3,508 ordinary files, levels 1 to 9 | +5.9% | at most +3.5% |
| Model, Wikidata and h06 | 582 and 939 k saved | within 4 k |

## Rules

- One worker, every file of the reader's (ordinary and made), this campaign's and the corpora: any above **+5%** stops one lane by the memory rule, and there is no further repair of its memory. Any above +4% is explained.
- 2, 4 and 10 workers: the reader's 43 files and this campaign's, medians of 15 beside two sets of shipped; above +5% and clear of the scatter stops it.
- Exactness, damaged input, planted faults, Rust 1.80 and the builds all again on the new trees.
- **The line of 600 stays.** One lane saves 582 k and does not meet it, whatever this repair brings.
- **Two lanes stay stopped.** They share this code and will hold less by it too, but it was written that nothing of theirs is measured for the rule again, and that stands. Their trees are made and checked for exactness only.

# Added after the build (27 December, 06:40 UTC). Nothing above was changed

## The repair is in a smaller candidate

The repair was first built into the tree of the two lanes with `--lanes 1` (J1 `7772802ac670...`, `../join`). It held on all it was measured on: 17,540 cases of 3,508 ordinary files at levels 1, 2, 3, 5 and 9, at most **+1.46%**, on average -24%; the worst made file +3.00%.
But one lane never pairs blocks, and that tree still carried all that pairs need: claims of several blocks, a budget, two heaps of buffers, a stock of second buffers, the two-lane loop. **`../one-lane` is the same decoder without it**, and is the candidate from here on:

- the pool's scheduling is the shipped one, untouched; the change to `placed/contiguous.rs` is one new function, `Decoder::read`, and the lines that call it (73 added, 13 removed, for 254 added before);
- the lookup loop is the same machine code, 1,130 bytes, compared byte for byte (`one-lane/asm.py`); the second lane's is gone, and so are the conditions for it;
- **only full blocks go to the lane.** Tiny ones went there too, for memory alone: the shipped reader wanted 900,100 bytes for symbols whatever the block. It now takes what the block's selectors allow, and reads a tiny block for fewer cycles.

One form in between was tried and dropped: the shipped reader left as it is, with `reserve_exact` for `reserve`. One word, and enough at level 9; at level 1 it is **+5.1 to +8.9%** on small files with a block of each reader, since 122 kB of state is then a twentieth of everything. So the
smaller buffers are not a nicety: they pay for the lane's state.

## Frozen: the fourth candidate, `../one-lane/patches/one.patch`

Tree `e19d8b0dd094...` (`digests.json`), frozen before its prices, its exactness run and its sweeps. The rules above apply to it as they stand, with one lane's forecast of 582 and 939 k saved within 4 k. What it does otherwise than the tree that this was written for (tiny blocks by the shipped reader) is worth 2 to 6 k a full block on Wikidata by
an old figure that is good to a few thousand only; a result above 586 k is therefore not a failure of the forecast, and one below 578 k is.

## Verdict: one lane is stopped by the memory rule too (27 December, 07:35 UTC)

An independent reader of the frozen candidate made valid files that break the 5%, seen again here to the byte with the supplied programs, at one worker and without scatter:

| file | what it is | shipped | one lane | |
|---|---|---:|---:|---:|
| `claim-padded-9` | 115 kB, one block of one byte that declares 18,002 selectors and pads its code lengths; `bzip2 -t` accepts it | 1,619 kB | 1,886 kB | **+16.5%** |
| `claim-tiny+small-1` | 11 kB, a block of one byte that declares 18,002 selectors, then a small full one | 1,455 kB | 1,578 kB | **+8.5%** |
| `claim-tiny+small-9` | the same at level 9 | 2,362 kB | 2,486 kB | +5.2% |

Several such streams with 2 to 10 workers: medians +20 to +61%, most of it from more workers being busy at the time; +17% with as many busy in both. A damaged file: +20%.
**What plain `bzip2` writes held**: +3.0% is still the most that anybody has found there.

The rule above says: any file above +5% stops one lane, *and there is no further repair of its memory*. So there is none. The candidate stays as frozen; what still runs on it is finished for the record and for whoever may decide otherwise.

**Why the repair could not hold.** It bounds a worker's state by what a header *claims* (selectors, bits up to the next candidate) and hopes that small symbol buffers pay for the rest. A header can claim everything and hold nothing. "The most there is", above, was true of the files thought of and is wrong.

**What would hold, not built and not priced.** A worker has the tables of two readers at once, 118 kB of the shipped one's and 122 kB of the lane's; and the list of runs is 144 kB more.
(1) One reader's tables at a time: a worker that turns from one to the other gives the first back. (2) The list of runs at the end of the symbols' own buffer: a run's record is 8 bytes and is read before the 50 symbols or more that it stands for are written, so the list, set flush with the end, is never overtaken.
(3) The buffer grown only after a header has been read through once. By reading, a worker then holds some 10 kB more than a shipped one on any input whatever. It would be a new candidate with its own forecast, and whether to have one is not for this page.
