# Results: piecewise composition of Open's pair-doubled map

**Verdict under the frozen rule: STOP.** On held-out Wikidata, Open's `Q1` pair-doubled map has
**1.69 rows per affine piece** (frozen bar: 6.1). A composer that pays once per piece instead of
once per row would still cost at least 2.80 / 1.69 + 0.29 = **1.95 ns per row** with interning
free, against the 0.75 ns per row that the doubled walk's whole ceiling is worth. Open's retained
map is row-granular: it has no band-level structure for pair doubling to ride on.

- Registration: [`registration.md`](registration.md), frozen at `4149ee12` before the held-out run.
  Base `origin/master` `e4c581b9`.
- Binary SHA-256 [`data/binary.sha256`](data/binary.sha256), sources [`data/sources.sha256`](data/sources.sha256).
  The census reads maps and counts; it times nothing, so the machine does not enter the verdict.
- Corpus: canonical `wikidata.bz2` (`82f65ace…`), 233 Open-admitted blocks; train `[0..117)`
  ([`data/pieces_train.tsv`](data/pieces_train.tsv)), held-out `[117..233)` run once
  ([`data/pieces_held.tsv`](data/pieces_held.tsv)).

## Census

A piece is a maximal row range on which the target advances by one per row and the key is
constant (`J`: the code; `Q1`: the pair `(c1, c2)` on a doubled row, `c1` on a kept row).

| split | rows | rows per `J` piece | rows per `Q1` piece | rows doubled by `Q1` |
|---|---:|---:|---:|---:|
| train | 13,042,101 | 1.80 | 1.60 | 88.4% |
| **held-out** | 13,525,480 | **1.90** | **1.69** | 88.2% |

Share of held-out rows by the width of the piece that holds them:

| piece width | 1 | 2 | 3-4 | 5-8 | 9+ |
|---|---:|---:|---:|---:|---:|
| `J` | 39.1% | 12.3% | 11.3% | 12.8% | 24.6% |
| `Q1` | 47.5% | 9.7% | 10.8% | 11.6% | 20.4% |

`J`'s affine pieces and its affine-with-one-code pieces are the same to within 85 pieces in 7.1M:
where the link is affine, the code almost never changes. Doubling fragments the pieces further
(1.90 to 1.69), because a piece of `J` maps onto several pieces of `J` and each intersection needs
its own pair key.

## Why it fails

`packed-pair-walk-l3` priced a per-row doubling round on this VM class at 2.80 ns per row before
interning (`arith_only`: gather, lengths, anchor test, key, store) and 4.81 ns with it
(`pair_hash`); a sequential fill costs 0.29 ns per row. Even granting free interning, collapsing
that work to once per piece needs about 6.1 rows per piece; with real interning it needs about
10.5. Open delivers 1.69. This is structural, not a tuning gap: Open retains exactly the rows in
thin L-runs (most of them runs of one or two), so successive retained rows are seldom successive in
the image, and the queue order breaks every band into short pieces.

## Outside the verdict

- The widest pieces are not enough either. Doubling only rows in `Q1` pieces of width 9 or more
  would touch 20.4% of rows, capping the gain at about a fifth of the 0.19x walk ceiling (under 4%
  of the walk) before paying to find those pieces.
- With per-row doubling already at the gather floor (`packed-pair-walk-l3`) and per-piece
  doubling ruled out here, a doubled map for Open would have to come out of the elimination itself,
  as longer retained words, not from wiring. That is the existing `LIMIT`/thin-run boundary, whose
  own sweep found `LIMIT = 16` optimal (dead-ends row for the `[0.15, 0.21)` r/n dissection).

## Limits

- Maps from the research copy of Open's construction (`open1::Open1Kernel`), not `src/open/` itself;
  `packed-pair-walk-l3` verified its output against the recorded `OpenCells` SHA-256 on all 233 blocks.
- Wikidata only. Prose and code have shorter retained words and thinner runs, which would not widen
  the pieces.
- The prices are VM prices. On the i9 a faster clock lowers the per-piece arithmetic but not the
  1.69 rows per piece; the bar would have to fall by 3.6x for the verdict to change.
