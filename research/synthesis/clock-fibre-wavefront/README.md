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

---

## Results

Reproduce with `sh checker/run.sh WINDOWS_DIR WORK_DIR` (about 7 minutes; C++17 and Python's standard library). It regenerates `data/` byte for byte; `data/SHA256SUMS` lists the files. The census itself runs in 17 seconds over both splits.

### Lemma (fibre order): proved; C1 checked

**Lemma.** Let `B = [l, h)` and let a floor be a list of disjoint exterior row intervals in increasing row order. Split each interval at run boundaries, map each sub-interval by `LF`, append its image to the list of its letter `c`, and concatenate the lists in increasing `c`. The result is a list of disjoint intervals in increasing row order. Cutting it at `l` and `h` keeps that order.

*Proof.* `LF` restricted to the rows with `L = c` is an increasing bijection onto bucket `c = [C[c], C[c+1])` (the LF property). A sub-interval carries one letter, so its image is an interval of bucket `c`. Within the list for `c`, sub-intervals were appended in increasing row order, so their images are increasing and disjoint. Buckets are disjoint intervals ordered by `c`, so concatenation in increasing `c` is increasing. Cutting an increasing list of intervals at two fixed rows keeps it increasing. ∎

So the fibres of the excursion clock are produced in row order by a **stable partition by letter**, the counting-sort step that `LF` itself is. No merge, sort or gather is needed. The lemma is the set form of the stable letter matching in `research/synthesis/placement-against-spelling/` (Mantaci, Restivo, Rosone, Sciortino 2007), oriented along `LF`.

**The orientation matters.** Along `Ψ = LF^{-1}` the same construction fails. The `Ψ`-images of one bucket are increasing, but the buckets' images interleave anywhere in `L`, so a sorted floor needs a merge of up to σ lists. The smallest counterexample is `L = ba`: the sorted set `{0, 1}` has `Ψ(0) = 1` and `Ψ(1) = 0`. Among all 419,513 nonempty row sets of the binary and ternary columns up to length 8, 268,103 have an unsorted bucket-concatenated `Ψ` image. This is why the GUID phase sets of `placement-against-spelling`, which run forward from the `$` bucket along `Ψ`, had no cheap sorted propagation, while the excursion clock, which runs along `LF` from its base, has one.

**C1** (`data/c1.txt`): every binary column up to `n = 10` and ternary column up to `n = 7` (5,325 columns), every interval, plus 8,000 random run-structured cases up to `n = 4,000`: 183,398 cases. In every case the wavefront's groups reproduce `induce`'s residual token column and residual `LF` row for row, `Σ step = S`, every floor is strictly increasing, and `W ≤ S`. **0 mismatches. PASS.**

### C2: held-out exactness and reproduction

On all 116 held-out blocks, for both bases, the wavefront reproduces `induce`'s residual (token per `B`-row and residual `LF`) with **0 mismatches**. B1 guards: `Σ S` = 8,870,593 and `Σ Δ` = 9,742,899, both exact. Groups total 1,546,491: the census's 1,545,397 independent representative paths plus 1,094 literal groups, exactly as in `census-heldout.tsv` (the protocol's "groups = 1,545,397" named the non-literal count). Training reproduces in the same way (8,641,318 and 9,306,075).

### C3: the fibre census (held-out; training alongside)

| B1 = `fixed:GF:1:4` | held-out | train |
|---|---:|---:|
| Open visits displaced, `Δ` | 9,742,899 | 9,306,075 |
| census strip visits `S` (walked representative paths) | 8,870,593 | 8,641,318 |
| **wavefront piece visits `W`** | **6,707,182** (`W/S` = 0.756) | 6,477,007 (0.750) |
| sub-pieces after run splits (stable-partition appends) | 8,244,961 (1.229 per piece) | 8,075,657 |
| exterior rows carried, `Σ|F_j|` | 78,907,734 (11.8 rows per piece) | 79,573,302 |
| passes per block, mean (max) | 129.5 (227) | 126.2 (209) |
| run-record lines touched, `R = 8` | 2,847,069 | 2,714,995 |
| of which streamed (same pass, next line) | 1,338,599 (47.0%) | 1,332,838 (49.1%) |
| **jumps `E`, `R = 8`** | **1,508,470** (0.225 per piece) | 1,382,157 (0.213) |
| **`E / Δ`, `R = 8`** | **0.155** (every block 0.109–0.224) | 0.149 (0.103–0.200) |
| jumps, `R = 4` (16-byte records); `E / Δ` | 2,092,897; 0.215 | 1,950,456; 0.210 |

| B2 = `"` bucket | held-out | train |
|---|---:|---:|
| `Δ` | 11,756,260 | 11,353,752 |
| `S`; `W` (`W/S`) | 16,572,046; 14,391,094 (0.868) | 15,524,738; 13,846,213 (0.892) |
| passes per block, max | 1,179 | 1,506 |
| jumps `E`, `R = 8` (per piece) | 4,007,412 (0.278) | 3,790,474 (0.274) |
| `E / Δ`, `R = 8` (per block) | 0.341 (0.276–0.490) | 0.334 (0.227–0.403) |

**GUID rows** (`cut_census.cpp::guid_rows`, 4,927,774 held-out rows, on which Open spends 4,193,211 visits). Under B1 the wavefront processes 2,720,783 pieces starting at GUID rows, with 479,347 jumps: **0.176 per GUID piece, 0.097 per GUID row**. The census walks 3,524,254 strip visits there. Under B2, whose excursions run through whole GUIDs, GUID pieces jump 0.314 times each.

### Frozen verdict (section 5, applied once, held-out, `R = 8`)

- **B1 `fixed:GF:1:4`: STREAMS.** `E = 1,508,470 ≤ 0.25 Δ = 2,435,725` (`E/Δ` = 0.155; every held-out block ≤ 0.224; also below 0.25 at `R = 4`).
- **B2 `"` bucket: MARGINAL** (`E/Δ` = 0.341; secondary, decides nothing about B1).

### What the verdict does and does not say

It says the fibres of this clock are **dense**. Pointwise, a clock on the residual costs a walk. Propagated sparsely from anchors (the 36 GUID phase sets of about 920 rows a block), it costs about one gather per row. Enumerated as the floors of the Kakutani tower over a short-return, range-testable base, it costs about one fresh line fetch per 4.4 pieces, and each piece carries 11.8 exterior rows. The base matters: B1 holds the punctuation, `-`, `0` and `1`, so its excursions are short and its low floors are large. B2 returns only at quotation marks, so its towers are up to 1,179 floors high and its floors thinner. This is the mechanism the protocol asked about, short towers giving dense fibres, and it is measured, not assumed.

It does **not** price a builder. The rule priced only jumps; these items are unpriced and must be paid by any builder:

- **8,244,961 stable-partition appends** (1.229 per piece) into at most σ output streams per pass, 0.85 of `Δ` in count. A 256-stream scatter cost 5.8 c/B in the T-vector build (`docs/journal/2026-10-27-compute-frontier.md`), so these are not free.
- **The spelling.** Floors share prefixes: a piece visited once at step `j` may carry several final groups. Materialising each group's return word costs the census's pool bytes, `S` + groups = 10,417,084 bytes held-out, either copied at splits or read back from a piece tree.
- **Per-pass setup**, about 130 passes a block.
- **Open's construction on the residual `D`**, which any builder of this cut still pays (`interval-cut-residual-builder`).

The relevant budget is that claim's i9 figure: builder plus Open's construction on `D` within C0 + g = 812.1 µs per block, about 627 µs a block for the strip work after `D`. Spread over the wavefront's 57,821 pieces a block, that is about 10.8 ns per piece, against 0.225 jumps, 1.23 appends and 1.55 word bytes per piece. The walked builder reached about 70 ns per strip visit (6.51× its budget). A paper estimate cannot decide this; a frozen microbenchmark and then the i9 can.

### What this changes in the programme's picture

- **The clock is primary in its fibres, not at its points.** The clock synthesis asked for clocks "cheaply evaluable from row data or context". Every pointwise form has failed on Wikidata (context clocks 0/6; GUID membership witnesses at 97.7%; certification trie at 1.51 `V_S`). The excursion clock over a range-testable base is not cheap at a point either (Proposition 8). But its fibres come in row order from a stable letter partition (proved), and on held-out Wikidata they are dense enough that a pass needs only 0.225 fresh (non-sequential) run-record lines per piece, and 47% of its line transitions stream. "What a cover by clocks buys" has a second answer beside dependent-read depth: **access order**. A fibre pass replaces dependent reads by monotone ones, and on this base the monotone reads mostly stream.
- **Direction is part of the structure.** Fibres sort for free along `LF`, not along `Ψ` (counterexample above). Placement-against-spelling's propagation ran along `Ψ` from the `$` anchors. An `LF`-oriented clock whose base is the bucket that *follows* a field (as B2's `"` does for GUIDs) gets the sorted order; whether it gets the density depends on tower height (B2: marginal).
- **The interval cut's acquisition problem changes form.** The walked builders paid a dependent or random access per strip visit. The wavefront visits 0.756 of the strip visits, because shared prefixes are visited once, and needs a fresh line for 0.225 of those. What remains to be priced is streaming work (appends, spelling), not latency. The sort-gather prescreen found that one radix sort already loses to the four-lane chase in cache; the fibre passes need no sort (the lemma), so that result does not price them.
- **GUIDs.** Under B1 the GUID third costs 0.097 jumps per GUID row in this route. It does not remove the GUID bytes; it changes how they are reached.

### Handoff (exact)

Per the frozen rule, an idea claim is opened: `frontier/claims/interval-cut-wavefront-builder.toml`. Its first step is a development-host microbenchmark, frozen before timing, of a run-record wavefront builder producing the byte-identical residual table of `fixed:GF:1:4` (the census's `induce` and this checker's comparison are its exactness gate). It must price appends, spelling and passes inside the clock. It earns i9 time only if builder plus Open's construction on `D` fits within C0 + g on the development host's own figures (`interval-cut-residual-builder` and `interval-cut-emitter-consumer`). After that comes the i9 builder arm against the 812.1 µs per block budget under the ordinary cooperative-recipe gates. The live `grothendieckian-synthesis--fused-interval-cut` investigation prices a different acquisition order (Open's elimination restricted to the cut); the two are alternatives for one budget, and whichever integrates first should cite the other.

No decoder, timing, queue entry or `src/` change was made.
