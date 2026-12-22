# Frozen plan: what a different Huffman → MTF/RLE2 handoff could delete

Written before any timing in this directory. Research only: no `src/` edit, queue row or release change.
Base: `origin/master` at `be447b48` (0.5.35, default features).

## Arms

Each arm covers a block from its header to its finished run records, through the shipped functions
except where a ceiling says otherwise. A ceiling supplies some of the work already done, copied into
a warm buffer outside the clock. None is a decoder. A supplied input is never charged, so each
ceiling is optimistic by at least the cost of producing it.

| arm | Huffman side | MTF/RLE2 side |
|---|---|---|
| `A` | shipped `read_item_compact_with_scratch` | shipped `runs::front_compact` |
| `S1` | shipped loop, staged chunks discarded | shipped front, symbols supplied |
| `S2` | as `S1` | shipped front without Pass 1; symbols and both bitmaps supplied |
| `S3` | no symbol stored at all, code lengths still walked | front without bitmaps or walk: one supplied `(rank, width)` pair a literal |
| `H`, `N`, `HD` | shipped / no-store / header and tables only | none |
| `W` | the whole warm-buffer block worker | |

`S3` bounds every representation that hands over complete runs, dense ranks, or both. It still does
the list moves, labels, counts and record writes, which the handoff cannot delete.

## Rule

1. Ceiling saving on a route = (A − ceiling)/W on this VM, and the same fractional saving of each
   stage put through the i9 stage prices. Routes stay separate: the warm-buffer pool (98.64 ms
   Wikidata ×4 at 10 threads, 197.86 ms ×1 at one thread) is not `decode_parallel`.
2. Below 1% of the route in either reading: STOP on the bound, no kernel.
3. At 1% or more: subtract the cheapest *measured* cost of producing the representation. If none of
   the prior producers fits inside the ceiling, a kernel is built only for a producer that differs
   from them in mechanism, with its own prediction committed first.
4. A kernel is KEEP only if the paired median of the whole handoff is at most 0.970 on Wikidata and
   at most 1.000 on text in both builds (default and JCC-32B), exact on output, block-end position
   and errors.

15 rotated rounds, one pinned core. Everything measured here is a VM result.

## Addendum 1: after the first default-build Wikidata run, before timing the arms it adds

The first run is `results/ceilings-default-wikidata.txt`: `S1` 0.26%, `S2` 0.62%, `S3` 2.30% of `W` on
Open. `S1` and `S2` stop under rule 2. `S3` goes to rule 3.

- `S4`: as `S3`, but the Huffman loop keeps its one store a lookup (still no copy out of the staging
  chunk). `S3` lets a producer emit nothing, which none can do. `S4` lets it compute every pair for
  free and write it for the price of today's symbol store. `S4` is the budget rule 3 spends.
- Column route (`records`, `random`, runts): the handoff is already one byte rank a literal. Arm `C`
  is shipped Huffman plus `mtf_compact`. Ceiling `C1` deletes every symbol store and supplies the
  symbols warm.

The first run's table is kept; the full set is rerun in both builds.
