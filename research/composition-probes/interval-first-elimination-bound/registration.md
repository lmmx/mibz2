# Registration: an interval-first elimination order on Open's residual (owner line III-T1)

**Investigation:** `decoder-composition--interval-first-elimination-bound` (mechanism
`open-residual-interval-first-elimination`), acquired 2026-12-08 04:20Z. Base `origin/master`
`6c750482`. Draws on `piecewise-pair-composition` (#2795): its crate is copied (`corpora.rs`,
`open1.rs`, `open2.rs`, `packed.rs`, `pairs.rs` unmodified); `main.rs` gains `bound` and
`bound-held`. Frozen before the held-out census is run. The train census
(`data/bound_train.tsv`) was read during development to check the premise; it is reported, not
used for the verdict.

## Question

Owner line III-T1 (decoder-composition lead 0, 8 December 03:41Z): eliminate Open's
context-interval rows first and the residual singletons last, so that the intermediate map stays
interval-wide while successors are in hand. It earns timing only if, on the 116 held-out blocks,
rows per affine piece of the intermediate map clear **6.1** (the #2795 bar) and a table entry and a
dependent load both disappear on the actual residual.

Before building any order, this asks whether *any* order can clear the bar.

## The bound

Open's walk runs `d -> s = next(d)` and emits `d`'s word, which ends with `L[s]` (the BWT byte of
retained row `s`). A piece on which the map is affine (`+1`) with one code carries one word, so
every row in its image `[s0, s0 + w)` has the same `L` byte. Hence, for any retained set `S`, the
images of the one-code affine pieces of the first-return map onto `S` partition `S` (in row
order) into intervals that never cross an `L`-byte change. Restricting to the residual
(`Res`: rows of width-1 maximal runs, plus the marked singleton split from a thick run): for every
`S` that still holds `Res`, the pieces whose image meets `Res` number at least the maximal
same-byte stretches of `Res` taken in its own row order. So

    residual rows per piece  <=  B_res = |Res| / stretches(Res)

for every intermediate map of every elimination order that eliminates the residual last, whatever
was eliminated first. The bound needs no construction; it is a count on the `L` column.

## Measured quantities (per block, pooled over the held-out split)

- `m`, `|Res|`, `stretches(R)`, `stretches(Res)`; `B_res` and `B_R = m / stretches(R)`.
- Premise checks on Open's actual map (copied construction, `LIMIT = 16`): the share of rows whose
  word ends with `L[next]` (must be 1), the number of actual one-code affine pieces whose image
  crosses an `L`-byte change (must be 0), and the residual rows per actual piece that meets `Res`.

## Validity (frozen)

VALID iff on the held-out split: last-byte share = 1, crossings = 0, `m` = 13,525,480 (#2795
held-out) and `|Res|` = 5,303,788 (#2800's held-out `LIMIT 1` retained count). Otherwise INVALID
and no verdict.

## Decision rule (frozen)

- **STOP** iff VALID and held-out `B_res < 6.1`: no interval-first (or any other) order that
  eliminates the residual last can hold the residual at 6.1 rows per piece; no construction and no
  timing are run. The verdict rests on an exact count, not on a VM timing, so no i9 run is needed
  to make it final (the owner's validation rule concerns timings).
- **CONTINUE** iff VALID and `B_res >= 6.1`: the bound does not decide; build an interval-first
  order and count its intermediate pieces and removed entries and loads (a new budget).

## Budget

One held-out census run; at most 90 minutes for the investigation including the write-up.
