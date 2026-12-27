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
