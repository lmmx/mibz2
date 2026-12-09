# Results: an interval-first elimination order on Open's residual

**Verdict under the frozen rule: STOP.** On held-out Wikidata, every elimination order that
eliminates Open's residual last leaves at most **1.031 residual rows per affine one-code piece**
(frozen bar: 6.1). No order of elimination can make the residual's intermediate map interval-wide;
no construction or timing was run.

- Registration: [`registration.md`](registration.md), frozen at `b412dbc3` before the held-out run.
  Base `origin/master` `6c750482`.
- Corpus: canonical `wikidata.bz2` (`82f65ace…`), 233 Open-admitted blocks; train `[0..117)`
  ([`data/bound_train.tsv`](data/bound_train.tsv)), held-out `[117..233)` run once
  ([`data/bound_held.tsv`](data/bound_held.tsv)). Binary and sources:
  [`data/binary.sha256`](data/binary.sha256), [`data/sources.sha256`](data/sources.sha256).
- The census counts; it times nothing, so the machine does not enter the verdict.

## The argument

Open's walk runs `d -> s = next(d)` and emits `d`'s word, which ends with `L[s]`, the BWT byte of
the retained row it returns to. A piece on which the map is affine with one code carries one word,
so its image is a row range with a single `L` byte. For any retained set `S`, the images of the
pieces therefore partition `S` without crossing an `L`-byte change. If `S` still holds the
residual (the rows of width-1 runs, plus the marked singleton), the pieces that meet the residual
number at least the residual's own same-byte stretches, taken in row order, whatever else has been
eliminated. That count is on the `L` column alone.

## Census (held-out, 116 blocks)

| quantity | value |
|---|---:|
| retained rows `m` | 13,525,480 |
| residual rows | 5,303,788 |
| **bound, residual rows per piece** (`|Res|` / 5,146,020 stretches) | **1.031** |
| bound, retained rows per piece (`m` / 7,080,086 stretches) | 1.910 |
| actual `J`, rows per one-code affine piece (7,111,942 pieces) | 1.902 |
| actual `J`, residual rows per piece meeting the residual | 1.003 |
| residual rows in actual pieces 6 or more wide | 0.13% |

Validity, as frozen: every word ends with `L[next]` (13,525,480 of 13,525,480); no actual piece's
image crosses an `L`-byte change (0); `m` and the residual count reproduce #2795 and #2800's
held-out figures exactly. Train is the same structure (bound 1.031 on the residual, 1.809 on all
retained rows; actual 1.801).

## What it means

1. **The residual alternates bytes at almost every row.** 5.30M residual rows form 5.15M
   same-byte stretches. A width-1 run is by definition flanked by other bytes, and the residual
   rows that follow one another in row order almost never share one either. Any composer keyed by
   one code per piece pays per residual row.
2. **Open's map already sits on the bound.** On all retained rows the actual map has 1.902 rows
   per piece against a bound of 1.910: the map is row-granular because the `L` column is, not
   because of the order or the queues of the elimination. #2795's 1.90 is explained, not just
   measured.
3. **The cited law does not transfer to this bar.** Run counts not rising under derivation keeps a
   context interval's induced map at no more pieces than its runs; it does not make those runs
   wider than the residual's, which are width 1 by construction.
4. **Line III's two routes are both closed on the residual.** Per piece: this bound (at most 1.03
   rows). Per row: a separate pass is at the gather floor (#2786) and Open's own endpoint step
   costs about 4x its break-even (#2800). A residual composition would need a step under about
   9.1 ns on the VM (#2800), not a different order.

## Outside the verdict

Keying a piece by the word without its final byte (which equals `L[next]` and could be read from
the `L` column) does not widen the pieces either: 1.902 rows per piece overall and 1.003 residual
rows per piece on held-out ([`data/prefix_held.err`](data/prefix_held.err)). The map's affine
breaks coincide with the byte changes; the code is not what fragments it.

## Limits

- Wikidata only; maps from the research copy of Open's construction (`open1`), verified against
  `OpenCells` by packed-pair-walk-l3 on all 233 blocks.
- The bound covers maps keyed by one code per piece, the composer #2795 priced. A composer that
  writes a distinct key per row is a per-row pass and falls under #2786 and #2800 instead.
