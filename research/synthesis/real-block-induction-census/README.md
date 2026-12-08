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

---

## Disclosed checker clarifications (found by C1, before the census was read)

1. **Token order of residual columns (the one permitted repair).** `induce` numbers residual
   tokens by group origin, but the wavefront's stable partition needs tokens numbered in the order
   of their LF images. `fw::wavefront` on the raw residual threw "floor not strictly increasing" on
   the first nested case. The nested arm now renames tokens by image start
   (`relabel_by_image`), a pure renaming checked to give a stable-LF column; runs, LF, mark and
   words are unchanged.
2. **Identity units, not rules.** Small random columns have several LF cycles, so "bytes = n" is
   checked as "bytes = rows on the cycles meeting the base" (equal to `n` on the one-cycle real
   blocks, where it is checked as `n`). The junction bound is checked in the column's own alphabet
   (nested exit names can split byte-word runs), so `distinct_tok` is reported beside byte-distinct.

No decision rule, base or price was changed.

## Results

`sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates `data/` byte for byte (`data/SHA256SUMS`).

### C1 and C2: exactness

- **C1:** 2,114 columns, 58,842 single cases (1,000 random) and 38,886 nested comparisons, **0
  failures** (`data/c1.txt`). Every identity of section 6 holds, including std(A) = P with exactly
  π runs, σ_route ≤ G, π ≤ r_B + G − σ_B, and nested LF, mark, routing and distinct byte words
  equal to direct induction.
- **C2:** all 1,165 (arm, level, block) rows on both splits valid, **0 identity failures**. All
  eleven held-out guards reproduce exactly (B1: V0, V, S, groups, W, sub-pieces, jumps; B2 direct:
  V, S, W, jumps).
- B3 is the `":` bucket (closing key quote then colon) on every held-out block.

### The census (held-out, 116 blocks, 104,398,845 bytes; per-block means in brackets)

| base | arm | \|B\| | G | distinct words | routing alphabet | translation pieces | rows/piece | word runs | Open V | tape instr | R (bytes/instr) | jumps8 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| B1 `fixed:GF:1:4` | direct | 25,491,111 | 1,546,491 | 926,423 | 493,595 [4,255] | 2,189,663 [18,876] | 11.64 | 2,206,572 | 3,782,581 [32,608] | 10,108,889 | 10.33 | 1,508,470 |
| B2 `"` | direct | 15,667,773 | 624,321 | 375,160 | 181,275 [1,563] | 863,606 [7,445] | 18.14 | 925,000 | 1,769,220 [15,252] | 15,688,712 | 6.65 | 4,007,412 |
| B2 `"` | nested in B1 | same | same | same | same | same | 18.14 | 925,000 | same | 3,194,395 | 32.68 | 360,252 |
| B3 `":` | direct | 4,749,485 | 772,958 | 436,850 | 185,816 [1,602] | 733,601 [6,324] | 6.47 | 799,271 | 1,321,211 [11,390] | 20,391,888 | 5.12 | 4,868,537 |
| B3 `":` | nested in B2 | same | same | same | same | same | 6.47 | 799,271 | same | 1,725,893 | 60.49 | 4,909 |

The nested rows count only that level's own wavefront (from the previous residual); the routing,
pieces and V columns are properties of the base and agree with direct by C2.

**Routing against spelling (confirms the synthetic reading on real data).** The minimal routing
alphabet is about half the distinct return words at every level (0.53, 0.48, 0.43), but
translation pieces are 0.992, 0.934 and 0.918 of the word runs. Separating routing from spelling
halves the alphabet and leaves the pieces almost unchanged. The exit-record bound σ_route ≤ G holds
with room (σ_route/G = 0.32 at B1), and the refinement bound π ≤ r_B + G − σ_B is loose (2.19M
against 3.40M at B1).

**The emission tape at B1** has R = 10.33 bytes per instruction (step-0 instructions included;
9.6 for the exterior alone, as the journal computed). It is sharply bimodal: GUID instructions
carry 1.11 bytes each (42% of instructions, 4.5% of bytes, 4.8% of those bytes in width ≥ 8),
the rest 16.99 bytes each (92% of bytes in width ≥ 8). Every level degenerates the same way on
GUIDs: R = 1.00 there at B2 and B3 direct.

### Frozen verdicts (section 7, held-out; training agrees on every verdict)

- **Q1, widening: B2/B1 WIDENS (1.558; training 1.637); B3/B2 NARROWS (0.357; 0.359).** One
  induction from B1 to the `"` bucket widens pieces from 11.6 to 18.1 rows. The further cut to
  `":` narrows them to 6.5: rows per piece depend on the base, not on depth.
- **Q2, does a nested level pay? Level 2: PAYS ONLY DEFERRED** (ΔV = 2,013,361 against nested
  jumps 360,252, ratio 5.59, but against jumps plus one streamed copy of the block, 2,448,228,
  ratio 0.822; 23 of 116 blocks pay). **Level 3: PAYS ONLY DEFERRED** (ΔV = 448,009 against
  4,909 jumps, ratio 91, but 0.214 with the copy; 0 blocks pay). Unpriced: 2,426,084 and 1,636,026
  appends.
- **Q3, nested against direct: NESTING SIMPLIFIES, to B2 and to B3.** To B2 the nested route
  (B1, then B2 in B1's residual) needs 0.848 of direct induction's tape instructions and 0.466 of
  its jumps; to B3, 0.737 and 0.385. Training: 0.885 and 0.462; 0.764 and 0.384.

## What the verdicts say

- **On real blocks nesting is cheaper than direct induction, the opposite of the synthetic
  result.** ChatGPT's 27,621-byte synthetic text needed more expression work nested than direct
  (41,911 against 30,452 collective calls). On Wikidata the nested wavefront to B2 runs on B1's
  residual, where one token is a whole level-1 word: its instructions carry 32.7 bytes, against
  6.65 for direct induction, and it needs 7,501 passes against 36,182. The level-1 residual is a
  real compression of the exterior paths, and the next induction walks it at word rather than
  byte granularity. Measured in the clock-fibre convention, the nested route to the `"` bucket
  has E/Δ = 1,868,722 / 11,756,260 = **0.159**, against **0.341** (MARGINAL) for direct
  induction (#2845): through B1, the `"` bucket's fibre route falls inside the STREAMS range.
  That is an observation from this record's counts, not a new frozen verdict on #2845's rule.
- **What a deeper level costs is the materialisation, not the wavefront.** The level-2 and
  level-3 wavefronts are nearly free in fresh lines (3,106 and 42 per block). Each level's
  materialised copy of the block, priced optimistically at 0.1 ns a byte, is what the dependent
  visits saved cannot cover. So **a second level pays only if word materialisation is deferred
  to one final pass** (ChatGPT's 12:42Z tiled emission), and that moves its cost into expression
  or tape-production work, which this census does not price. Per-level materialisation of
  recursion is obstructed at both depths here: 0 of 116 blocks at level 3, 23 at level 2.
- **Bytes per dependent visit.** Open emits 7.72 bytes per visit held-out (n/V0). The final walk
  over B1, B2 and B3 would emit 27.6, 59.0 and 79.0, if each level's words were contiguous. The
  journal's test was whether a construction (not a pass) can raise that. Nesting does so cheaply
  in wavefront work; the copy is the bill.
- **The leverage is still at the first induction, with one refinement.** The journal's paper
  estimate (a second level saves about 80 µs per block, so probably does not pay) is borne out
  under per-level materialisation. The refinement is that the second level's *acquisition* is
  cheap on real data: 27,538 instructions and 3,106 fresh lines per block. A builder that emits
  B1's words once and walks B2 inside B1's residual is a better use of the level than inducing B2
  directly.

### Caveats

- A census with paper prices, not a timing. A jump is priced at one Open visit, a streamed byte
  at 0.02, appends and passes at zero: optimistic for the fibre route throughout.
- The materialised copy is charged as one full streamed copy of the block per level. A level
  that materialises only words that change would copy less; that variant is not measured.
- B3 is one frozen choice (the largest two-byte bucket in `"`). Its narrowing says that cuts
  inside the key-closing context fragment pieces, not that every third level would.
- Training is reported, never used to decide.

## Handoff

- **Deferred emission is the open price.** Q2 says levels pay only if words are materialised
  once at the end. The next bounded question is the tape-production cost of deferred
  materialisation on real blocks: producing the final tape for B2 through B1's residual (3.19M
  nested instructions plus B1's 10.1M held-out), in level-synchronous passes, against the 2.0M
  visits the level saves.
- **For `interval-cut-wavefront-builder`:** the nested route to the `"` bucket streams in the
  clock-fibre sense (E/Δ = 0.159), so a builder of B1 that is then reused to reach B2 is worth
  registering beside the B1 builder, if the B1 builder's own test passes.
