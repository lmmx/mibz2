# Registration: piecewise composition of Open's pair-doubled map

**Investigation:** `decoder-composition--piecewise-pair-composition` (mechanism
`open-wiring-pair-composition`), acquired 2026-12-08 02:08Z. Base `origin/master` `e4c581b9`.
Draws on `decoder-composition--packed-pair-walk-l3` (its crate is copied: `corpora.rs`,
`open1.rs`, `open2.rs`, `packed.rs`, `pairs.rs` unmodified; `main.rs` gains a `pieces` mode).
Frozen before the held-out census is run. The train census (`data/pieces_train.tsv`) was read
during development and is reported, not used for the verdict.

## Question

`packed-pair-walk-l3` found that pair-code doubling (`Q1`: row `u` links to `J(J(u))` with a
code for the joined word when both words are inline, joined length <= 16, and `J(u)` is not an
anchor) has a 0.81x walk ceiling, but any separate pass that reads every row's successor costs at
least the bare independent-gather floor (0.76 ns per row on this VM), the same as the ceiling's
whole value (about 0.75 ns per row). It handed on: can construction supply the doubled map without
a per-row pass?

Open writes its retained map band by band: a band gives a contiguous destination range one word
code, and the byte queue gives each destination its link, so `J` is piecewise affine (`J(u+1) =
J(u)+1` with one code on a piece). The doubled map is then piecewise affine too, and a composer
working per piece (one successor lookup, one length/anchor test and one pair key per piece, then a
sequential fill of the piece's rows) would pay per piece rather than per row. The question is
whether Open's pieces are wide enough for that to fit the budget.

## Measured quantity

Per block, on maps from the copied Open construction (`open1::Open1Kernel`, `LIMIT` as shipped):

- `pq`: the number of maximal row ranges on which the `Q1` doubled map is affine (target `+1`)
  and carries one key (the pair `(c1, c2)` for a doubled row, or `c1` for a kept row).
- `R = m / pq`, pooled over the held-out blocks (total rows over total pieces).

## Decision rule (frozen)

Prices come from `packed-pair-walk-l3/data/floor_train.txt` on the same VM class: a round's
per-row work without interning (gather, lengths, anchor test, key, store) is 2.80 ns
(`arith_only`); a sequential fill is 0.29 ns per row (`copy`). Granting the composer the most
favourable case, where interning is free, the per-piece work replaces the per-row work and only the
fill stays per row:

    cost per row = 2.80 / R + 0.29  <=  0.75   iff   R >= 6.1

- **CONTINUE** (build and time a piecewise composer against `Q1`'s per-row round) iff held-out
  `R >= 6.1`.
- **STOP** iff held-out `R < 6.1`: per-piece composition cannot fit the budget even with free
  interning, and no timing is run.

Held-out split `[117..233)` of the 233 Open-admitted canonical Wikidata blocks (`82f65ace…`), run
once. Exactness of the underlying maps is inherited from `packed-pair-walk-l3` gate 0 (same code,
same corpus); the census reads the maps and emits nothing.

## Budget

One held-out census run; at most 90 minutes for the whole investigation including the write-up.
