# Investigation: why endpoint-induction bands are derived-column runs, and what upstream can supply

Append-only record for `permutation-product-discovery--induction-band-correspondence`.
Registration frozen at `b1d36f981ea8e30dc3330ea40240eee7ed5dafda`
([`registration.md`](registration.md)) before any checker output. Diagnostics and mathematics
only: no timing was run, no constructor or decoder code changed.

## Pins

- Base: `origin/master` `31e68d5cc60ff5a48f83b275e0184c49f0d5416f`.
- Endpoint induction: the Stage 1 reference `endpoint_first_return` in
  [`endpoint_ref.py`](../../permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py)
  (unchanged; `v4d` matches it per anchor on 431/431 blocks), fed one maximal labelled band per
  run of `L`, as `v4d` is.
- Checker: [`check.py`](check.py) (`python3 -I check.py > data/check.json`, 2 min 45 s), output
  [`data/check.json`](data/check.json), hashes in [`data/SHA256SUMS`](data/SHA256SUMS).
- Empirical companion (not repeated here): `derived-column-rle-constructor` census at
  `d76065b846e0c958879b6e7207402c91e1686f56`, which found `741,512 = 741,399 + 111 + 2` on the
  116 held-out blocks with no non-maximal band.

## 1. Setting

`L` is any column of length `n`; `F` its sorted column; `FL` its standard permutation (stable
sort of `L`), so `F[i]` is emitted when stepping from row `i` to `FL(i)`, and `LF = FL^{-1}`. Single
cycle, several cycles, and non-primitive columns are all allowed.

**Fact 0.** Row order is the order of forward spellings `F[i] F[FL(i)] F[FL²(i)] …` (ties only
between rows with equal infinite spellings). In particular, if rows `z1 < z2` share a prefix `q`,
every row between them shares `q`, and `FL^{|q|}` is increasing on rows sharing `q`.

**Bands of FL.** Row `y` starts a maximal labelled band iff `y = 0`, or `F[y] ≠ F[y-1]`, or
`FL(y) ≠ FL(y-1) + 1`. Inside one `F`-bucket `c`, `FL(y-1)` and `FL(y)` are consecutive
occurrences of `c` in `L`, adjacent exactly when they lie in one run of `L`. So the maximal bands
are in bijection with the runs of `L`; write `B` for their starts, `|B| = r = r(L)`.

**Sections.** `A = [a, b)` is a row interval. `τ(x)` is the first return time of `x ∈ A`,
`T_A(x) = FL^{τ(x)}(x)` and `word(x) = F[x] … F[FL^{τ(x)-1}(x)]`. A *maximal band* of `T_A` is a
maximal run of rows of `A` with equal word and consecutive images. A context section is
`I(w)`, the rows whose spelling starts with `w`. `π_A(y)` is the row of `A` whose excursion
contains `y`, i.e. `y = FL^j(π_A(y))` with `0 ≤ j < τ(π_A(y))` (unique when `y`'s cycle meets `A`).

**Endpoint induction** cuts the bands of `FL` at `a` and `b` in domain and image, conjugates `A`
to the prefix and eliminates the suffix from the tail. It never merges two pieces. Its surviving
Side-0 bands are the *itinerary cylinders* of `A`: the maximal runs of rows of `A` that pass
through the same sequence of initial pieces before returning. (That endpoint induction and the
gap tracer give the same labelled map pointwise is proved in
[`2026-11-18-open-return/proof.md`](../../../docs/journal/2026-11-18-open-return/proof.md#computing-the-open-map-by-endpoint-induction);
that its bands are exactly the cylinders is checked below on every case: `E = P` in §6.)

## 2. Theorem 1 — on an interval, induction bands are the maximal bands

**Theorem 1.** For any column and any row interval `A = [a, b)`, the itinerary cylinders of `A`
are exactly the maximal bands of `T_A`. Their starts are
`{a} ∪ π_A(Cut)` with `Cut = B ∪ {LF(a) if a > 0} ∪ {LF(b) if b < n}`.

*Cut lemma.* Let `x-1, x ∈ A`. Step their orbits together. While neither has returned and both
sit in one initial piece, `FL^j(x) = FL^j(x-1) + 1`. Their itineraries first differ at the first
`j` where either `FL^j(x)` starts a piece (`FL^j(x) ∈ B`, or `FL^j(x) = b` / `= a` after the
image cuts), or exactly one of the two has entered `A`. In the latter case the one that entered
is at `a` (then `FL^{j-1}(x) = LF(a)`) or the one left outside is at `b` (then
`FL^{j-1}(x) = LF(b)`). In every case some `FL^i(x)` with `i < τ(x)` lies in `Cut`, so
`x ∈ π_A(Cut)`. Conversely if `FL^i(x) ∈ Cut` with `i < τ(x)` and `x - 1 ∈ A`, the itineraries of
`x - 1` and `x` differ at the first such `i` (or earlier). ∎

*Sandwich lemma: every cylinder start is a genuine band boundary.* Let `x` start a cylinder,
`x - 1 ∈ A`. If `word(x-1) ≠ word(x)` the boundary is genuine. Otherwise both spell the same `u`
and return at the same time, and `T_A(x-1) < T_A(x)` by Fact 0. Their itineraries split at some
`j < |u|` at a cut point, so `z1 = FL^{j+1}(x-1)` and `z2 = FL^{j+1}(x)` are not adjacent: some row
`g` lies strictly between them. Writing `u = p·c·q` with `|p| = j`, both `z1` and `z2` start with
`q` and then enter `A` after `|q|` steps (rows `T_A(x-1)`, `T_A(x)`). By Fact 0, `g` starts with
`q` and `FL^{|q|}(g)` lies strictly between `T_A(x-1)` and `T_A(x)`, hence in the interval `A`. So
the images are not consecutive and the boundary is genuine. ∎

A genuine boundary is always an itinerary boundary (equal itineraries give equal words and
consecutive images), so cylinders and maximal bands coincide. ∎

## 3. Theorem 2 — on a context section, induction bands are the runs of `L_D`

**Theorem 2.** For a context section `I = I(w)`:

1. the induction bands are in bijection with the runs of the derived column `L_D` (the word of
   the excursion *arriving* at each row of `I`, in row order), so their number is `r_D`;
2. `r_D ≤ r(L)`.

*Proof of 1.* By the derived-BWT theorem
([§1.1](../../../docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md)),
rows of `I` are rows of the derived BWT with `F_D(x) = word(x)` sorted and `T_I` its forward
standard map, `L_D(T_I(x)) = word(x)`. A maximal band of `T_I` is a maximal domain run with equal
`F_D` and consecutive images; its image is then a run of equal `L_D`, and every `L_D` run is the
image of one such band. Theorem 1 finishes. ∎

*Proof of 2 (backward charging).* Take adjacent rows `j, j+1 ∈ I` with `L_D(j) ≠ L_D(j+1)`.
Walk both backwards by `LF`. While `L` agrees at the current rows, `LF` keeps them adjacent. Let
`i` be the first step at which either `L[j_i] ≠ L[j_i + 1]`, or one of the two walks has reached
`I` (an arriving excursion starts there). If both reached `I` together, the words agree, which is
excluded. If exactly one did, the pair is `(a-1, a)` or `(b-1, b)` and the two rows are
`q·rot(j)` and `q·rot(j+1)` for the common spelling `q` (`|q| = i ≥ 1`), with `rot(j)` and
`rot(j+1)` both starting with `w`. Both rows therefore start with the same string `q·w`, whose
first `|w|` letters decide membership of `I`, so both are in `I` or neither is: contradiction.
Hence the boundary is charged to an `L`-run gap `(j_i, j_i + 1)` reached before either walk met
`I`. The charge is injective: if `(k, k+1)` reached the same gap at step `i' > i`, then
`LF^{i'-i}(k) = j ∈ I`, so `k`'s walk met `I` before step `i'`. Adding the first run,
`r_D ≤ 1 + (r - 1)`. ∎

For a general interval the boundary pairs `(a-1, a)`, `(b-1, b)` can be charged, giving only
`r + 2`, and that is attained (§5). The context property is what removes the two boundary cuts.

## 4. Theorem 3 — the marked row and the 113

`v4d` uses `A' = I ∪ {p}` with `p = orig_ptr`, in compact (row) order.

- `p ∈ I` (`Inside`): `A' = I`, bands `= r_D`.
- `p` on a cycle missing `I` (`OutsideDisjoint`): `p` is a fixed point of `T_{A'}`, bands
  `= r_D + 1`.
- `p ∉ I` on a cycle meeting `I` (`OutsideMeeting`). Let `s = π_I(p)`, with `I`-word `s1 s2` split
  at `p`. Let `δ ∈ {0,1,2}` count neighbours of `s` inside its maximal band of `T_I`. Let `μ = 1`
  iff the neighbour of `s` on `p`'s side (`s - 1` if `p ≥ b`, `s + 1` if `p < a`) has word `s1`
  and its image is adjacent to `p` in compact order (`b - 1` or `a` respectively); else `μ = 0`.
  Then

  - maximal bands of `T_{A'}` `= r_D + 1 + δ - μ`;
  - induction bands (cylinders) `= r_D + 1 + δ - μ·[p ∈ {a-1, b}]`.

  So induction bands are non-maximal exactly when `μ = 1` and `p` is not row-adjacent to `I`, and
  then by exactly one.

*Proof.* Only `s`'s itinerary changes when `p` becomes an anchor; `s`'s cylinder splits into at
most three pieces (`δ`), and `p` forms its own band. `p` can never join a neighbour's band in the
domain: equal words `s2 = u'` with `u'` an `I`-word would make `p`'s spelling start with `u'w`, hence
with `w`, so `p ∈ I`; and if the neighbour is `s` itself, `s`'s image is `p`, at the compact end, so
the images cannot be consecutive. On the image side, `s` (now word `s1`, image `p`) joins its neighbour exactly
when `μ = 1`. When `p` is row-adjacent, `A'` is an interval and Theorem 1 makes the cylinders
maximal, so the join is also a cylinder join; when it is not, `p` and the neighbour's image are
separated by rows outside `A'`, the image cut at `b` (or `a`) separates the itineraries, and the
cylinder count keeps the extra band. ∎

**The held-out numbers.** `Inside = 5` contribute `0`; `OutsideMeeting = 111` contribute `1 + δ`
each, with `δ = 0` in 110 blocks and `δ = 2` in block 108 (the split excursion's word recurs);
`μ = 0` throughout. Hence `741,512 = 741,399 + 111 + 2`, as the constructor census measured.

**Smallest counterexample to "induction bands are always maximal".** Text `bbaa`, `L = baba`,
rows `aabb, abba, baab, bbaa`, `orig_ptr = 3`, `w = a`, `I = [0, 2)`, `A' = {0, 1, 3}`.
`T_{A'}`: `0 →a→ 1`, `1 →a→ 3`, `3 →bb→ 0`. In compact order rows `0, 1` have word `a` and images
`1, 2`: one maximal band; the induction keeps them apart (`E = 3`, `M = 2`), because `1`'s image
`3` lies beyond the image cut at `b = 2`. `L_D = (abb, a)`, `r_D = 2`, `δ = 0`, `μ = 1`.

## 5. Each dropped hypothesis, with a counterexample

| hypothesis dropped | what fails | smallest recorded case |
|---|---|---|
| `A` an interval (random row subsets) | cylinders non-maximal in 359 / 5,536 | `L = 10110`, `A = {0,2,3,4}`: `E = 3`, `M = 2` |
| `FL` a standard permutation (arbitrary labelled permutation) | cylinders non-maximal in 6,136 / 1,029,112 | `FL = (1,0,3,2)`, `F = 0000`, `A = [1,3)`: `E = 2`, `M = 1` |
| marked row inside `I` | Theorem 3 terms `δ`, `μ` | `bbaa` above |
| `A` a context section, not just an interval | `r_D ≤ r` weakens to `≤ r + 2`, attained | `L = 1110000`, `A = [1,6)`: 4 bands, `r = 2` |
| maximal initial bands | cylinders inherit any spurious initial cut | any non-maximal input, e.g. one piece per row gives `|A|` cylinders |

Standard permutations among the arbitrary ones (320 cases) gave no non-maximal case, as Theorem 1
requires.

## 6. Exhaustive check

`data/check.json`, 2 min 45 s. No assertion failed; every `fail` counter is absent (zero).

| suite | cases |
|---|---:|
| primitive, Lyndon representatives, binary `n = 2..14` (2,536 texts), ternary `n = 2..9` (3,499 texts), every context `|w| ≤ 3`, every marked row | |
| multi-cycle binary columns `n = 2..10` (1,820 columns) | |
| context sections meeting every cycle | 187,797 |
| context sections missing some cycle | 17,088 |
| marked row outside, same cycle (`OutsideMeeting`) | 700,532 + 9,836 |
| marked row outside, other cycle (`OutsideDisjoint`) | 10,454 |
| every row interval, primitive texts `n ≤ 11` / `n ≤ 9` | 161,718 |
| seeded texts `n = 15..200`, alphabets 2..6, half repetitive | 2,000 texts |

Checked on every case: reference per-anchor map equals the spelled map; on context sections
`E = M = P = r_D` and `r_D ≤ r` (maximum `r_D - r = 0`); on every interval `E = M = P`
(maximum `M - r = 2`); with the marked row, `M = r_D + 1 + δ - μ` and
`E = M + μ·[p separated]` (`δ = 0/1/2` in 680,660 / 18,520 / 1,352 meeting cases on full
sections; `μ = 1` in 15,218 row-adjacent and 17,530 separated cases, the latter exactly the
non-maximal ones).

## 7. Question 2 — can upstream structure supply `L_D` without a walk?

Model: one decode of one block; costs are row-level dependent accesses (a walk), induction steps
(endpoint eliminations) and sequential passes over runs. Prices use measured counts only: `v4d`
held-out census (`n = 104,398,845` rows, `K = 11,996,922` steps, initial pieces `7,509,132`,
bands `741,512`), and the Stage 3 table of the
[`v4` receipt](../../../frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md)
(three valid cells: `ctrl_open_fwd_4lane` `C + E = 518–540 ms`; `v4d` `C + E = 1,078–1,122 ms`,
`prop = 708–782`, `disc = 106–126`, `tbl = 196–208`, `E = 42–54 ms`).

**7.1 What MTF/Huffman supply for free.** An MTF index `0` repeats the previous byte, so `L`-run
boundaries are exactly the nonzero MTF symbols and run lengths are the RUNA/RUNB groups. With the
run bytes (inverse MTF over the `r` nonzero symbols) and one counting pass over runs, the band
starts `B` in `F` coordinates cost `O(r + σ)` and touch no row. That is the whole input of the
induction (`initial pieces / n = 7.19%`).

**7.2 What `L_D` needs beyond that.** By Theorems 1–2, the run starts of `L_D` (in domain form) are
exactly `{a} ∪ π_I(Cut)`: each parent cut point projected backwards along its orbit to the last
visit of `I`. Everything else in `L_D` (the band's word and delta) is spelled along the same
orbits. `L` determines all of this, so there is no informational obstruction; the question is
purely the cost of the projections. Two parts are local and free:

- cut points already in `I` project to themselves (`B ∩ I`);
- at a first-letter section `w = c`, a row `j` of bucket `c` with `L[j] = c` receives the
  one-letter excursion `c` from `LF(j)`, so `L_c(j)` and the cyclic predecessor are read off `L`.

The rest needs orbit information. On the held-out blocks only `r_D / r ≈ 0.099` of the
projections are distinct: about nine parent cut points fall into each derived band.

**7.3 Through Open's bands.** Induction is transitive: `T_I = (T_{S ∪ I})|_I`. Open's
construction for a last-column section `S` extends to `S' = S ∪ I` with at most four more strip
cuts (the two ends of `I` in domain and image), so `T_{S'}` costs about Open's `C`. Going on to
`I` must eliminate `S \ I`, the retained narrow rows, which is the same serial traversal that
Open's own emission performs. So `L_D` through Open costs at least Open's `C` plus a pass
comparable to Open's `E`, plus the `L_D` table: at least Open's own decode total. Open's bands
reduce the work to the retained rows but cannot undercut a single Open decode; they pay only where
one table is reused.

**7.4 Direct induction is already walk-free; its price is per step.** Endpoint induction is the
supply mechanism the question asks for: inputs from 7.1, `K = 11.997 M` steps for `104.4 M` rows
(`8.70` rows per step), output exactly the run-coded `L_D` plus `111 + 2` primary-row pieces. It
loses on constants. Break-even with Open's `C + E` allows `43–45 ns` per step all-in. `v4d`'s
non-elimination phases alone (`disc + tbl + E = 356–388 ms`, cell by cell) leave `131–185 ms` for
elimination and interning, i.e. at most `11–15 ns` per step, against the measured `59–65 ns`
(`prop / K`). Producing `L_D` instead of edges does not move this: the constructor claim found
`v4e/v4d = 0.95–1.04` on all cells.

**7.5 Cyclic orders within first-letter sections.** These are `T_c` for every byte `c`. Each is
supplied by an induction as above, with `r(L_c) ≤ r(L)` bands by Theorem 2, but each induction
eliminates `n - n_c` rows separately. A single walk produces all of them at once in `n` steps by
keeping the last row seen per byte (`σ` registers). For the whole first level, then, the walk is
the cheaper supply; for one section, induction is, at `K` steps.

**Scoped conclusion.** In this model no upstream object supplies the run boundaries of `L_D`
without orbit projection. MTF/Huffman supply the cut points (free), Open's bands supply the
projections only at the price of Open's retained-row traversal, and endpoint induction supplies
them in `n / 8.7` steps at a measured per-step cost four to five times the break-even. This is an
accounting result with an explicit model, not a lower bound for every algorithm: a primitive that
computes `π_I` on batches of cut points, or an elimination step under about `15 ns`, would escape
it.

## 8. Verdict

- **Question 1: proved.** Last-column endpoint induction on a first-column context section
  produces exactly the maximal bands of the return map (Theorem 1), and these are the runs of the
  derived column (Theorem 2). The difference on the held-out blocks is the marked row,
  `1 + δ - μ` per `OutsideMeeting` block (Theorem 3), which gives the measured `111 + 2`. In
  general the identity "induction bands are maximal" fails only through `μ`, with a four-row
  counterexample. A new consequence is `r(L_D) ≤ r(L)` for every context section; general
  intervals reach `r + 2`.
- **Question 2: scoped negative.** Upstream structure supplies the inputs, not the projections.
  The cheapest known supply of `L_D` remains endpoint induction, priced at an elimination step of
  at most `11–15 ns` all-in to tie four-lane Open.
- **Smallest distinct next question.** Theorem 2's charging argument computes `π_I` from the
  `L`-run gaps by lockstep backward walks; whether those walks can be batched across cut points
  sharing an orbit segment (fewer than `K` dependent operations) is a constructor-golf question,
  not taken here.
