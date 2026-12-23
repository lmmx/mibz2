# The Huffman to MTF handoff: the bound is too small (22 December 2026)

**Verdict: STOP, no kernel built.** Suppose Huffman handed MTF finished `(rank, run length)` pairs
and computing them cost nothing. On Open Wikidata that would save 1.1–1.8% of a warm block decode on
a VM. Priced for the i9, it is 3.4 ms of 197.86 at one thread and 1.6 ms of 98.64 at ten. For
`decode_parallel` it is about 1.7 ms of 256.95, or 0.65%. The cheapest producer measured so far
spends most of that before it does any run arithmetic.

Research only, from `master` at `be447b48` (0.5.35). Files, commands and raw results:
[research/explorations/huffman-mtf-handoff](../../research/explorations/huffman-mtf-handoff/README.md).
All timings are VM results; i9 figures are shared prices applied to VM fractions, not i9 runs.

## 1. The handoff today

Huffman (`Huff::decode_run`) looks up 10 bits at a time in a 4 KiB table. An entry holds up to three
symbols, written with one 4-byte store into a 1 KiB staging chunk. Full chunks are copied into
`SymBuf`.

What crosses is `CompactSymbols`: one byte a symbol, **every RUNA and RUNB digit included**; a side
list of positions for the rare symbol 256; the byte map; the BWT origin; the CRC; the end symbol.
End of block is the buffer's length. The block-end bit position stays in the bit reader.

`runs::front_compact` then does the rest in two passes:

1. It rereads every symbol, 64 at a time, into two bitmaps: which are literals, and which run digits
   are which.
2. It walks the literal bitmap. Each step rereads one literal's rank, reads the whole run length out
   of the bitmaps, moves the list, counts, and writes a `(byte, length)` record.

Two real blocks:

| | Wikidata block 1 (Open) | text block 0 (not Open) |
|---|--:|--:|
| symbols, end symbol excluded | 89,729 | 419,590 |
| literals / run digits | 51,184 / 38,545 | 257,409 / 162,181 |
| runs of digits | 16,068 | 98,303 |
| table lookups | 42,456 | 196,511 |
| bytes stored by lookups (at most) | 167,895 | 773,810 |
| bytes copied into `SymBuf`, then reread by pass 1 | 89,729 | 419,590 |
| bitmap bytes written, then read | 22,448 | 104,912 |
| literal ranks reread by pass 2 | 51,184 | 257,409 |
| record bytes written | 112,772 | 517,492 |
| rows expanded to | 899,931 | 899,985 |

The Wikidata block starts `27 1 1 0 19 2 34 …`. The digits `1 1 0` are worth 2 + 4 + 4 = 10, so rank
27 has length 11. Pass 2 finds that in one step and writes byte 57 with length 11.

**Already fused:** several symbols a lookup; run arithmetic with list moves, counts and records.
**Not fused:** Huffman with the front, which run back to back on one worker over a buffer in L2.

**Open against non-Open:** the handoff and the front are the same code. They part afterwards, when
`OpenCells::cap` chooses the inverse. The real split is earlier: blocks with few run digits
(`records`, `random`, tiny blocks) go to `mtf_compact`, which writes a full byte column. There, Huffman
already hands over one dense rank a literal.

So both starting questions are half answered. Pass 2 already takes a run whole, but its digits are
stored first. The column route already gets dense ranks; the records route does not.

## 2. The closest earlier attempts

| attempt | what it ruled out |
|---|---|
| [`mtf-rle2-handoff-split`](../../research/composition-probes/mtf-rle2-handoff-split/README.md), 7 December, i9, the closest | Free ranks and widths saved 1.88 ms, then 1.63 ms [−0.69, 3.95], of about 80 ms at eight workers. Neither resolved from zero. List moves and records are the price. It used two-byte symbols, so it did not settle today's handoff. |
| `rle2-bitmap-huff-scanner`, 2 December | Building the bitmaps in Huffman: 1 ms saved in MTF, 18–19 ms added to Huffman. |
| `rle2-executing-huff-front`, 15 December | A table that executes runs: 1.505–1.610× the two stages, 11 to 56 instructions a step. |
| `avx2-rle2-collapsed-huff-mtf-open`, 4 December | Removing MTF's run branches moves them into Huffman. |
| `fused-huff-rle2-mtf-acquisition`, 13 December | Handing over in L1-sized chunks: a tie at 1.002×. |

MTF-fold and SplitMTF/FlatQ change what MTF hands **on**, not what it receives. Both stopped on
blocks that are not Open: MTF-fold on text, SplitMTF/FlatQ on `runs`.

## 3. What a new handoff could delete

Each ceiling supplies some finished work for free and keeps the rest of the shipped code. All matched
the shipped records, counts and block-end position on 383 Wikidata and 52 text blocks before timing.
No block took the scalar fallback, so fallback costs nothing here.

Saving as a share of the whole warm block worker. Ranges cover every run in both builds:

| supplied free | Open Wikidata | text (not Open) |
|---|--:|--:|
| `S1`: no copy into `SymBuf` | 0.1–1.1% | 0.0–0.3% |
| `S2`: also both bitmaps | 0.3–0.7% | 0.0–0.4% |
| `S3`: `(rank, length)` pairs, Huffman stores nothing | 1.9–2.6% | 1.2–1.8% |
| `S4`: as `S3`, but one store a lookup is paid | 1.1–1.8% | 0.9–1.1% |

`S1`'s 1.1% is one run of five; the others are at most 0.4%, and `S2` deletes strictly more. On the
column route, deleting every symbol store saves 0.9–1.2% on `random` and −0.6–0.9% on `records`.
Wikidata's 150 small non-Open blocks take under 0.2 ms together, too little to resolve.

`S4` is the budget. Something must write the pairs, so `S3` cannot be reached.

| route, i9 prices | Huffman + front | `S4` saves | share |
|---|--:|--:|--:|
| warm pool, Wikidata ×1, one thread, 197.86 ms | 59.2 ms | 3.4 ms | 1.7% |
| warm pool, Wikidata ×4, ten threads, 98.64 ms | 27.8 ms | 1.6 ms | 1.6% |
| `decode_parallel`, ×4, ten threads, 256.95 ms | 28.4 ms | 1.7 ms | 0.65% |

The last row borrows the warm pool's CPU-to-wall factor, since none is recorded for that route.

## 4. What making the pairs costs

At one thread, against that 3.4 ms:

| producer | added cost |
|---|--:|
| wider table entries, before any run work (measured 1.085–1.099× Huffman) | 2.7–3.1 ms |
| branch on "this lookup holds a run digit" (4.06M modelled misses × 3.36 ns) | 13.6 ms |
| table that executes runs (measured 1.505–1.610× the stages, charged to Huffman only) | 16.0–19.4 ms |
| bitmaps built in Huffman (measured, another VM, part of Wikidata) | 18–19 ms |

A table alone cannot finish runs. Of 4,289,862 runs on Open Wikidata, 66% have all their digits in
one lookup, but only **3.0%** also have both neighbouring literals there. The other 97% need state
carried to a later lookup. Text is 9.2%. That carry is what each earlier producer paid for.

The budget is 0.28 ns a lookup to break even, and 0.12 ns to keep 1% of the one-thread decode. That
is one to two cycles, then less than one. The plan allowed a kernel only for a producer that fits and
works differently from these. None was found.

## 5. Limits

- The ceilings are medians with wide rounds (`S4` ranged up to 1.009× the shipped pair). The STOP
  rests on the producer costs as much as on the ceiling.
- `S3` and `S4` use a front written for this probe. A better one would raise the ceiling.
- Producer costs come from other machines and older baselines.
- The shared price file splits MTF's price by hand and gives pass 1 0.20 ns a symbol, or 5.0 ms at
  one thread. This VM puts it nearer 0.5 ms. If 5.0 ms were right, bitmaps from Huffman would still
  cost more than three times what they save.
- No kernel exists, so there was no new malformed-input behaviour to test.

## 6. The next decisive test

Test the producer alone, before any consumer. Change `decode_run` to emit finished pairs into the
staging chunk, keep the 4 KiB table, and time it against the shipped loop on both Wikidata and text.

- **Continue** only if it adds at most 0.12 ns a lookup (about 4.5% of the Huffman stage) on Wikidata
  and no more than text's own `S4` saving on text.
- **Otherwise this stays closed.** Reopen for a carry that needs no wider entry and no data-dependent
  branch, or for an i9 run of `S4` that saves clearly more than 1.7%.

The larger price is elsewhere in the same stage. List moves and record writes were about 90% of MTF
in the 7 December i9 run, and no handoff touches them.
