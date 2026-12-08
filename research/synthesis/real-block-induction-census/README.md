# Real-block induction census: routing, pieces, tape and nesting on held-out Wikidata

- **Investigation:** `grothendieckian-synthesis--real-block-induction-census`
- **Mechanism:** `nested-interval-cut-induction-census`
- **Frozen protocol base:** `origin/master` `40fdff23fd` (8 December 2026). Written before any checker code. Run beforehand: the existing column preparation (`assembly_open_prepare.py`, `interval-cut-position-census/checker/prep.cpp`; 431 CRC-checked blocks, 233 admitted, 117 train and 116 held-out) and one structural check that the `"` bucket lies inside B1 on every held-out block (it does, starting at B1's left end; no census quantity was computed).
- **Draws on (provenance only):** `docs/journal/2026-12-08-routing-and-spelling` (the census it asks for), `research/synthesis/clock-fibre-wavefront` (the wavefront and its held-out figures), `research/synthesis/interval-cut-position-census` (the reference `induce`).

---

## Frozen pre-data protocol

### 1. Question

The 8 December routing-and-spelling exchange left one measurement open on real blocks
(`docs/journal/2026-12-08-routing-and-spelling/README.md`, sections "Census worth running", 12:24Z,
12:38Z and 12:42Z). On synthetic JSON:

- separating routing from spelling halved the alphabet but left translation pieces unchanged;
- one more induction raised rows per piece from 3.30 to 7.46;
- nesting cost more expression work than inducing directly to the same final base;
- crude paper arithmetic said a second level probably does not pay, so the leverage is at the
  first induction.

This census asks, on the 116 held-out Wikidata blocks:

> For the interval-cut base B1 and a nested chain inside it, what are the minimal routing alphabet,
> the translation pieces of the induced permutation, word runs and rows per piece, and the emission
> tape's bytes per instruction (GUID and non-GUID)? Does nesting widen translation pieces? Does a
> nested level remove more dependent Open visits than its own wavefront costs, and is the nested
> route cheaper or dearer than **direct induction** to the same final base?

Form: **(c) a census** with a paper-priced verdict. No constructor, no timing, no decoder change.

### 2. Material

- Reference code, included by path and unmodified:
  `research/synthesis/clock-fibre-wavefront/checker/fibres.cpp`, which itself includes
  `research/synthesis/interval-cut-position-census/checker/cut_census.cpp`
  (`from_bytes`, `induce`, `retained`, `bucket_grid`, `guid_rows`, `fw::wavefront`, `fw::compare`).
- Corpus and columns exactly as those two records: `bench-data` `a0692452b6`,
  `windows/wikidata-20261019`, corpus SHA-256 `82f65ace…9915`. Held-out decides; training is
  reported alongside.
- Held-out guards to reproduce (from `clock-fibre-wavefront/data/summary.txt`): for B1,
  `Σ V0` = 13,525,480, `Σ V` = 3,782,581, `Σ S` = 8,870,593, groups 1,546,491,
  `W` = 6,707,182, sub-pieces 8,244,961, jumps at R = 8 1,508,470. For the `"` bucket direct:
  `V` = 1,769,220, `S` = 16,572,046, `W` = 14,391,094, jumps 4,007,412. A difference voids the
  census until explained.

### 3. Bases (frozen chain)

All three are row intervals, each inside the previous.

- **B1** = `fixed:GF:1:4` = `[gf[1], gf[4])` of `bucket_grid` (the census's chosen cut).
- **B2** = the `"` bucket `[C['"'], C['"' + 1])`.
- **B3** = the largest two-byte context bucket inside B2: rows whose text begins `"c` for the byte
  `c` with most rows (ties to the smallest `c`). The second byte of row `r` is `F[Ψ(r)]`.

### 4. Arms

- **Direct:** `induce` and the wavefront from the original column `L` to each of B1, B2, B3.
- **Nested:** B1 from `L`; then B2 from B1's residual column (B1-local coordinates); then B3 from
  B2's nested residual column. Residual columns are `induce(…, keep_residual = true)`'s token
  columns with their first-return LF.

### 5. Quantities (per block, arm and level)

On the level's base `B = [l, h)` in its column `C` (bytes for direct, tokens for nested), with
`P` the first-return permutation on `B` (B-local residual LF):

- `|B|`, groups `G` (exit records, literal included), strip visits `S`;
- **routing alphabet** `σ_route = 1 + des(P⁻¹)`;
- **translation pieces** `π = 1 + #{i : P(i+1) ≠ P(i) + 1}` and rows per piece `|B| / π`;
- **word runs**: runs of `induce`'s token column (`residual_runs`); **distinct words** in bytes,
  by a 61-bit polynomial hash composed through the levels;
- `r_B` (runs of `C` inside `B`) and `σ_B` (distinct symbols of `C` inside `B`);
- Open's dependent visits on the residual, `V = retained(tokens, mark)` (the census convention),
  and `V0 = retained(L)`;
- the **wavefront**: pieces `W`, sub-pieces, exterior rows, passes, and line jumps at R = 8 (the
  clock-fibre convention: a non-sequential 64-byte line of run records);
- the **emission tape**: instructions are the wavefront's sub-pieces plus `r_B` step-0
  instructions (the base's own symbols). An instruction of width `w` on a symbol of byte length
  `b` emits `w·b` bytes. Reported: instructions, bytes (must equal the block size `n`), bytes per
  instruction `R`, the share of bytes in instructions of width ≥ 8, and all of these split by
  whether the instruction's first row (mapped to original coordinates) is a `guid_rows` row.

### 6. Exactness checks (zero failures required)

- **C1, small cases** (exhaustive binary columns `n ≤ 9`, ternary `n ≤ 6`, every interval; nested
  pairs `[l1, h1) ⊇ [l2, h2)` for binary `n ≤ 7`; plus 1,000 seeded random columns): the
  instrumented wavefront used here equals `fw::wavefront` (groups, `W`, sub-pieces, `S`, jumps)
  and `fw::compare` passes; the **minimal routing column** `A` (letter `j` on the rows of the
  `j`-th ascending run of `P⁻¹`) has stable standardisation `P` and exactly `π` runs; `σ_route ≤
  G`; `π ≤ r_B + G − σ_B`; the junction bound `word runs − π ≤ distinct words − 1`; byte lengths
  of the base's words sum to `n`; tape bytes equal `n`; nested residual LF and mark equal direct;
  nested distinct byte words equal direct.
- **C2, held-out:** all of C1's identities on every block, level and arm, and the guards of
  section 2.

### 7. Decision rules (frozen; applied once, held-out aggregate)

Paper prices in units of one dependent Open visit (about 5 ns, #2755), taken from the journal's
12:38Z arithmetic: a jump = 1 (clock-fibre convention); a streamed byte = 0.02 (0.1 ns, the
optimistic end of 0.1 to 0.2 ns); appends, passes and expression work = 0 (optimistic,
reported). `n` is the total block bytes.

- **Q1, widening.** `WIDENS` if held-out rows per piece at B2 is at least 1.5 times that at B1,
  `NARROWS` if at most 1.0 times, else `FLAT`. Same reported for B3 against B2.
- **Q2, does a nested level pay?** For level `j ∈ {2, 3}`: benefit `ΔV_j = V_{j−1} − V_j` (direct
  arm `V`); optimistic cost `C_opt = jumps8` of the nested `j−1 → j` wavefront; materialised cost
  `C_mat = C_opt + 0.02 n` (one streamed copy of the block per level).
  `PAYS` if `ΔV_j > C_mat`; `OBSTRUCTION` if `ΔV_j ≤ C_opt`; otherwise `PAYS ONLY DEFERRED` (the
  level pays only if materialisation is deferred to one final pass, moving the cost to expression
  work this census does not price).
- **Q3, nested against direct.** For B2 and B3, compare the nested route's total wavefront work
  (sum over its levels) with direct induction from `L`, on two counts: tape instructions and
  jumps8. `NESTING SIMPLIFIES` if nested is at most direct on both; `DIRECT CHEAPER` if nested is
  greater on both; otherwise `SPLIT`.

The rules are not changed after data. Training is reported, never used to decide.

### 8. Budget

One session. Checker in C++17, standard library only, single-threaded, under 30 minutes on both
splits. At most one repair of the checker for a bug found by C1 or C2 before the census is read.
