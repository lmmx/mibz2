# One compact dictionary, on every base

**Closed, 27 December 2026.** Exact and safe, and worth about 0.4 ms of the 126 ms x4 call (-0.4 to +1.2). On distinct text its
sign is not known. No i9 time is asked for it, alone or as an arm beside the frame pool.

`BRANCHES.md` reconciles the eight scratch-materialization branches. M1a and D5a are one layout under two names: `u32` offsets, one byte pool, the 256
byte values as ordinary words, 16 bytes of padding. This build is that layout with M2c's reuse of the long words the RLE1 edit makes. Left out because
they are counted elsewhere or stopped: the strip copy (b2v9 and H81 remove it), Strip8, every tape encoding.

It was built on six bases and each was run: stock, b2v9, H81, the frame pool, and the frame pool on b2v9 and on H81. LB64 needs the slots this removes, and stopped.

## Price

A full block, dictionary less its base. Callgrind, L1 32 KiB. D is the default layout, J the 32-byte-aligned one.

| | instructions | loads | L1 load misses | mispredictions |
|---|--:|--:|--:|--:|
| Wikidata D, on stock / b2v9 / H81 | -388 / +844 / +28,365 | +64k to +69k | -2,588 / -2,461 / -2,469 | -532 / -555 / +329 |
| Wikidata D, on frames / frames+b2v9 / frames+H81 | +4,047 / +7,545 / +34,740 | +65k to +74k | -2,439 / -2,233 / -2,297 | -518 / -544 / +258 |
| Wikidata J, on stock / b2v9 / frames / frames+b2v9 | +4,003 / -21,131 / +8,808 / -5,548 | +64k to +70k | -2,586 to -2,236 | -604 to -826 |
| distinct D, three windows, four bases | +25k to +57k | +75k to +124k | -2,370 to -3,511 | -110 to +58 |
| distinct J, one window, four bases | +31k to +57k | +120k to +124k | -3,134 to -3,506 | -195 to -483 |

The effect is the same on every base, so nothing is gained or lost by composing. The base is 10.2 to 14.8 million instructions.

- **Memory lines.** Scratch lines read from memory a block, less those a fill takes, mean of nine replay cells: stock 14,551 to 14,075, b2v9 14,691 to 13,896, frames 9,086 to
  8,494, frames+b2v9 9,301 to 8,634. About 600 a block. The second-level misses saved are the same lines and are not added.
- **Page faults**, first x4 call, ten rounds: -1,327 +- 59 on stock, -1,442 +- 53 on b2v9, -1,485 +- 77 on frames, -1,549 +- 100 on both. Later calls: 0 to -1,107.
  On distinct text (500 blocks) it is not resolved: +1,361 +- 610, -328 +- 458, -305 +- 426, -1,381 +- 929.
- **One worker on this VM**, paired, not evidence about the i9: x4 -0.09 +- 0.38% on stock, +0.32 +- 0.45 on frames, -0.43 +- 0.39 on H81, -0.22 +- 0.47 on frames+H81.
  Distinct +0.39 +- 0.28, +0.91 +- 0.45, -0.11 +- 0.57, -0.26 +- 0.36.
- **Memory lines on distinct text**, a 60-block window: 32,059 to 30,916 on stock, 14,890 to 13,594 on frames. One cell of nine on frames went the wrong way. At 32 cycles a line that is about 0.7 ms for as many blocks as x4 has, before
  25,000 to 57,000 more instructions a block, which take back 0.1 to 0.3. One worker on this VM is slower. So: level, or slightly ahead at ten workers.
In milliseconds of x4: lines 0.35, pages 0.22, L1 0.1, mispredictions under 0.1. That is 0.66 (0.33 to 1.02), and **0.4 (-0.4 to +1.2)** after an allowance for how
count forecasts missed on the i9 (`../i9-4111/README.md`). More than 0.5 has a chance of about 0.43, more than 1 about 0.12. 128 paired rounds in both
layouts resolve +-0.4 ms, so a run would most likely say nothing.

**Reopens if** LB64's excess on the i9 is shown to be memory stalls (150 million cycles a call or more). LB64 grew what this shrinks, and then each dictionary line would cost
a full latency and this could be worth up to 3 ms. That is given under one in ten.

## Exact

- Output equals stock's on 17 files at 1, 4 and 10 workers, two calls, on all six bases. After the corrections it was run again on frames+H81.
- An independent check made 24,432 comparisons on four of them, with debug assertions: overwritten buffers, forced collisions in the reuse table, forced refusals with the
  rollback checked against a snapshot, damaged and re-checksummed streams. No difference in bytes, error or route. 2,624 more here on the frame bases and H81.
- Library tests with the reviewers' corrections in: 353 pass on stock, 355 on H81, 362 on frames+H81, 0 fail, 7 ignored each. Miri passes, including the AVX2 loop in the reviewer's copy (480 calls); 480,000 more under
  AddressSanitizer.
- Not done: a unit test of the 512-entry reuse table by itself. It is covered through whole decodes, with collisions forced.

## Safe

One `unsafe` body is new: `spell_dict_body`, the speller for offsets. Its argument, restated by the independent reviewer:

1. Page reads stay inside the page: the cursor moves by one code from the first to `cnt`.
2. Every code is below the word count. **Nothing checks this at the speller.** Every link is wired with a word's code or rewritten with one, no word is added after,
   and the capture records the tape from those links and takes the dictionary with them.
3. `Dict::take` proves the offsets never fall and end at the pool's length before 16 zero bytes are added. So a word and `INLINE` bytes from its start can be read.
4. At the loop head the limit is at least 16 bytes past the cursor for each code left. A short word writes 16 and moves on by no more. A long one is copied only if this holds after it.
5. Page, dictionary and output are separate borrows. The AVX2 body runs only where the CPU has it.

The review found no defect and three faults in the text: a comment that said the capture had verified the codes, the missing invariant of (4), and that a refusal
after the tape is recorded relied on the caller's reset. `review_fixes.py` makes the three changes and the patches here have them. Any adoption needs its own B5 review.

## Files

`dict-on-*.patch` each apply to `29ce1ebc` with `patch -p1` and give the whole source of that build. `apply.py` and `review_fixes.py` make the change on another base,
`b2v9-to-h81.patch` moves a b2v9 build to H81. Counts: `counts.txt`, `counts-j.txt`, `cgt.py`. Faults: `faults.*.txt`, `fd.py`. Replay: `replay*.txt`, `replay*.arms`. `ptr.py` and `frames-pointers.patch` are steps on the way to the frame bases, superseded by the whole patches. Reviews: `review.json`.
