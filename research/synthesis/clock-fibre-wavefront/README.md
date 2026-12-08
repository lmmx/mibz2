# Fibres of a partial clock by monotone passes: does the excursion clock stream?

- **Investigation:** `grothendieckian-synthesis--clock-fibre-wavefront`
- **Mechanism:** `clock-fibre-monotone-passes`
- **Frozen protocol base:** `origin/master` `07624df160` (8 December 2026). Written before any checker code. The only thing run beforehand was the existing column preparation (`assembly_open_prepare.py` and the census's `prep.cpp`), which reports block counts only (431 CRC-checked blocks, 233 admitted: 117 train, 116 held-out).
- **Draws on (provenance only):** `grothendieckian-synthesis--interval-cut-position-census` and `grothendieckian-synthesis--placement-against-spelling`.

---

## Frozen pre-data protocol

### 1. Question

The clocks synthesis asks to *make the clock primary*: partial equivariant clocks on a column, "defined on a region, cheaply evaluable from row data or context, failing at exits", and "state exactly what a cover by such clocks buys in dependent-read depth" (`docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis.md`, prompt item 3 and sections 7–8). The integrated records have tested the clock **pointwise**, and every pointwise route has failed:

- context clocks, 0 of 6 fixed-format grammars (`research/permutation-product-probes/context-clock-numeric-induction/`);
- GUID membership and phase, which for 97.7% of member rows have a witness that `L` and the bucket cannot decide them (`research/synthesis/placement-against-spelling/`, section C3).

A clock can be presented in another way, by its **fibres**. Take a range-testable base `B = [l, h)` (a row interval, so membership is one comparison) and the first-return clock on the excursions out of it:

```
φ(x) = j   iff   x = LF^j(b) for some b in B with LF^t(b) not in B for 0 < t <= j.
```

`φ(LF x) = φ(x) + 1` wherever both lie outside `B`, and `φ` resets at the exits (landings in `B`). It is a partial equivariant clock in the synthesis's sense, defined on every exterior row of a cycle that meets `B`. Its fibres `F_j = φ^{-1}(j)` are the floors of the Kakutani tower over `B`. They are exactly the levels at which a builder of the induced system on `B` (the interval-cut residual) acquires its strips.

Evaluating `φ` at one row needs a walk back to `B` (Proposition 8 of the synthesis). **Enumerating its fibres in row order does not.** This investigation asks:

> Can the fibres `F_1, F_2, …` of the excursion clock over a range-testable base be produced in increasing row order by monotone passes over the run records Open already builds, with a stable partition by letter in place of any merge, sort or gather? And on the held-out Wikidata blocks, are those fibres dense enough that the passes **stream** through the run records rather than miss on them? Priced against the Open visits the base displaces, could a fibre-pass builder of the induced system pay where the walked builders did not?

This is form **(b) a bridge** with its paper estimate before any implementation, resting on a **(d) reformulation** (pointwise evaluation of a clock replaced by fibre enumeration) whose first consequence (the order lemma below) is proved and checked.

**Not in scope.** No constructor, no timing, no decoder change. The live hold `grothendieckian-synthesis--fused-interval-cut` asks whether Open's own streaming elimination, restricted to the cut, produces the induced table. That is a different mechanism (Open's elimination order). This record prices a different acquisition order (tower floors) and owns no construction.

### 2. Material (exact paths and pins, at the base above)

- `docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis.md`, sections 7–8 and 10 (torsor sheaf, Proposition 8, the computational contract).
- `research/synthesis/interval-cut-position-census/` (README and `checker/cut_census.cpp`). Chosen rule `fixed:GF:1:4`, held-out: 9,742,899 displaced Open visits (72.0% of 13,525,480), 8,870,593 strip visits over 1,545,397 groups. `cut_census.cpp` is **included by path and unmodified**; its `from_bytes`, `induce`, `retained`, `bucket_grid` and `guid_rows` are the reference.
- `research/synthesis/interval-cut-residual-builder/README.md` (walked builder STOP, about 70 ns per strip visit) and `frontier/dead-ends.tsv` rows for the derived wavefront constructor and the wavefront-factored constructor (i9 STOPs at 2.08–3.00× four-lane Open; their run-space tables were cheap, their per-run LF spelling walks were not).
- `research/synthesis/placement-against-spelling/README.md` (stable letter matching lemma; membership against walk).
- `frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md` (in cache, a single radix sort costs 2.4× the four-lane chase; the binding quantity is loads in flight).
- `frontier/dead-ends.tsv`, row "word-capped labelled doubling of Open T by independent gathers": one independent-gather round costs about one four-lane walk visit.
- Corpus and columns exactly as the census: `bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `windows/wikidata-20261019`, corpus SHA-256 `82f65ace…9915`, via `assembly_open_prepare.py` and `interval-cut-position-census/checker/prep.cpp`. The **116 held-out blocks** decide; the 117 training blocks are reported alongside.

### 3. Definitions (frozen)

- Column `L`, `n` rows, stable `LF`, mark as in `cut_census.cpp::from_bytes`.
- **Run records:** the maximal runs of `L` in row order, one record each. `ρ(x)` is the index of the run containing row `x`. A record holds its start row, letter and `LF` of its start, so `LF(x) = LF(start) + (x − start)` is read from the record. Open's run pass already produces these records; building them is not charged here.
- **Bases** (frozen catalogue, both range-testable):
  - **B1** = `fixed:GF:1:4`, `[gf[1], gf[4])` of `cut_census.cpp::bucket_grid` (the census's chosen cut). This is the verdict base.
  - **B2** = the `"` bucket `[C['"'], C['"'+1])`. Its excursions are the JSON string bodies read backwards, which contain every GUID. Secondary verdict.
- **Bundle wavefront.** Floor 0 holds, for each letter `c` in increasing order, the interval `J_c` of `LF` targets of the `B`-rows with `L = c`, cut at `l` and `h`. Pieces inside `B` are exits at step 0 (the census's literal groups). Every exterior piece `[x, x+w)` at step `j` is split at run boundaries. Each sub-piece, one letter `c`, maps by `LF` to a contiguous interval in bucket `c`. The images are collected per letter, in floor order, and concatenated over `c` in increasing order. The result is cut at `l` and `h`. Pieces inside `B` exit at step `j+1`; the rest form floor `j+1`. A **wavefront visit** is one exterior piece processed at one step: `W = Σ_j |floor_j|` (pieces).
- The final exits are the induced system's groups: (target start, width, exit row, step). **Exactness:** they must equal, as a multiset, the groups of `cut_census.cpp::induce` (first, width, exit), and `Σ_groups step` must equal its `strip_visits` `S`.
- **Line touches.** In each pass, the run records the floor's pieces cover, in floor order, are mapped to 64-byte lines at `R` records a line (`R = 8`, 8-byte records, primary; `R = 4`, 16-byte records, reported). A line equal to the previous line of the same pass is free. A line one past it is **streamed**. Any other line is a **jump** (a fresh, non-sequential line). `E = Σ` jumps over all passes.
- **Δ:** Open visits displaced by the base, `V0 − V(B)` with `V0 = retained(L)` and `V(B)` the residual's retained rows, both from `cut_census.cpp`.
- **GUID rows:** `cut_census.cpp::guid_rows`. Wavefront visits and jumps whose piece starts at a GUID row are reported separately.

### 4. Claims and checks (frozen)

- **Lemma (fibre order).** If a floor is listed in increasing row order, the construction above lists the next floor in increasing row order, with no merge. *Proof to be written in the record; the claim is that LF restricted to the rows of letter `c` is increasing onto bucket `c`, and buckets are ordered by `c`.* The same is **not** true of `Ψ = LF^{-1}`: images of a sorted set, concatenated by bucket, need not be sorted. The check must exhibit a counterexample.
- **C1 (exhaustive small cases).** Every binary column with `n ≤ 10` and every ternary column with `n ≤ 7`, every interval `[l, h)` with `0 ≤ l < h ≤ n`: the wavefront's groups equal `induce`'s, `Σ step = S`, every floor is strictly increasing, and `W ≤ S`. Plus 2,000 seeded random run-structured columns up to `n = 4,000` with random intervals. Zero mismatches required. Ψ counterexamples counted.
- **C2 (held-out exactness and reproduction).** On all 116 held-out blocks, for B1 and B2: wavefront groups equal `induce`'s with zero mismatches. Guards for B1: `Σ S` = 8,870,593, groups = 1,545,397 and `Σ Δ` = 9,742,899 exactly, since the reference code is unmodified. A difference voids the census until explained.
- **C3 (fibre census).** Per base and block: `W`, `S`, groups, passes (maximum step), `Σ|floor|` in rows, lines, streamed lines and jumps at `R = 8` and `R = 4`, the same restricted to GUID pieces, and `Δ`.

### 5. Paper estimate and decision rule (frozen; applied once, held-out, `R = 8`)

Price one **jump** at one Open visit: an independent non-sequential line fetch, which the dead-end row above measured at about one four-lane walk visit. Price streamed lines at zero. Everything else is reported as items and left unpriced: the stable-partition appends (one per sub-piece), word-pool bytes and per-pass setup. Pricing streamed lines and appends at zero makes `E` **optimistic** for the fibre route.

For base B1:

- **STREAMS** if `E ≤ 0.25 Δ`. The fibre route's non-sequential fetches are at most a quarter of the walk it would replace. An idea claim is then opened for a run-record wavefront builder of `fixed:GF:1:4`, to be priced by a frozen microbenchmark and then i9 consumer-plus-builder replication under the ordinary gates.
- **OBSTRUCTION** if `E ≥ 0.6 Δ`. The fibres are too sparse to stream. Fibre enumeration of this clock costs fresh fetches on the scale of the walk it replaces, before any unpriced item. Recorded as a scoped dead-end for fibre-pass builders of this base.
- **MARGINAL** otherwise, with the exact handoff.

B2 gets the same rule as a secondary verdict. It decides nothing about B1.

### 6. Budget

One session. Checker in C++17, standard library only, single-threaded, under 30 minutes on the held-out and training blocks together. At most one repair of the checker for a bug found by C1 or C2 before the census is read; the frozen rule is not changed after data.
