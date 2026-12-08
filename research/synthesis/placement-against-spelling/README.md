# Placement against spelling: what a producer of GUID spellings must already have walked

- **Investigation:** `grothendieckian-synthesis--placement-against-spelling`
- **Mechanism:** `guid-field-row-membership`
- **Frozen protocol base:** `origin/master` `ed947ae9bed0c88f30fa677e0bfaa37585420b81`. Frozen on 8 December 2026 before any census code was written. Only the existing block preparation had run: `assembly_open_prepare.py` and the census's `prep.cpp`. It reports admitted-block counts and nothing about fields or rows. A one-block look at decoded text (block 218, held-out 0) fixed the field grammar below: 962 `$` bytes, all of them followed by an 8-4-4-4-12 hex GUID; 922 upper-case and 42 lower-case hex fields.

---

## Frozen pre-data protocol

### 1. Question

The programme lead (`frontier/claims/grothendieckian-synthesis.toml`, "Placement against spelling") says:

> Given each block's distinct GUID spellings and the unpaired start and end rows of their fields, reading back a mean of 3.15 bytes from each end pairs every field (106,440 fields). Placement is cheap once the spellings are known; no cheap producer of the spellings and boundaries is known. Find one, or prove what any such producer must already have walked.

This investigation splits a producer into three parts:

1. **membership and phase:** which rows of the block's BWT start inside a GUID field, and at which offset;
2. **spelling given membership:** the field strings and their boundary rows;
3. **placement given spelling:** attaching each spelling to the walk.

It asks which part carries the cost. It proves and checks that parts 2 and 3 need no gathers once part 1 is known. It then measures exactly, on the held-out blocks, what part 1 costs under each known route. The result is either a producer, or an obstruction with witnesses that says what any producer in a stated model must already have walked.

### 2. Material (exact paths and pins, at the base above)

- `frontier/claims/grothendieckian-synthesis.toml` (the lead, the ground, the standard).
- `research/synthesis/open-residual-run-floor/README.md`. Its `guid_hex` class gives 4,192,731 held-out Open visits, 31.0% of Open, at 1.18 bytes per visit, with 81.69% on singleton runs.
- `research/permutation-product-probes/context-clock-numeric-induction/INVESTIGATION.md`. Its `F5_guid_hex_36` row covers 106,440 fields. It reports phase certification of 96.1% at `(L, F_4)` and 100.0% at `(L, F_8)`, with "no way to move from it".
- `research/synthesis/interval-cut-position-census/` and `research/synthesis/interval-cut-residual-builder/README.md`. The census cut fragments GUIDs; the residual builder was a STOP at about 70 ns per strip visit.
- `frontier/dead-ends.tsv`, row "word-capped labelled doubling of Open T by independent gathers": one independent-gather round costs 4.9–5.8 ns per row, about one visit of the matched four-lane walk. Row "wider K>4 MLP, decoupled batch-chase…": four coupled lanes beat every wider or decoupled chase.
- `docs/site/blog/2026-11-27-stages-built-to-fit-together.md` (four lanes, sixteen anchors, forward links).
- Corpus: `bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `windows/wikidata-20261019`, corpus SHA-256 `82f65ace…9915`. The columns come from `docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py` and `research/synthesis/interval-cut-position-census/checker/prep.cpp`, unchanged. They give 431 CRC-checked blocks and 233 admitted. The **116 held-out blocks** are the population. The 117 training blocks are read only by check C3.

### 3. Definitions (frozen)

For a block, let `w` be its RLE1 text (length `n`, cyclic, as bzip2 sorts it). Rows are the sorted rotations, `L` is the last column, `F` the first, `LF` maps the row of rotation `i` to the row of rotation `i-1`, and `Ψ = LF^{-1}`.

- **Field:** a position `i` with `w[i] = '$'` and `w[i+1..i+36]` matching `[0-9A-Fa-f]{8}-…{4}-…{4}-…{4}-…{12}` (case is not mixed in this check; either case is allowed). Its **phase-`j` row** is the row of rotation `i + j`, for `j = 0..37`. Phase 0 is the `$` row, and phase 37 is the row after the field (normally `"`).
- **Member set** `S`: the rows of phases 1..36. `R_j` is the set of phase-`j` rows. The **exits** are `A = R_1` (their `LF` is a `$` row). The **entries** are `B = R_36` (their `Ψ` lies outside `S`).
- **Candidate rows:** rows whose `F` byte is a hex digit (either case) or `-`. A member row is always a candidate.
- **Key** `κ_k(r) = (L[r], F_k(r))`, where `F_k(r)` is the first `k` bytes of the rotation. `F_1` is free: it is the bucket of `r`, a prefix sum of the histogram.
- **Certification depth** `D(r)` of a candidate row: the least `k ≥ 1` such that every row sharing `κ_k(r)` has the same membership as `r`, and for a member the same phase. Also `D_F(r)`, the same with `F_k` alone (no `L`).
- **Open's visits on the fields** `V_S`: Open's retained rows (rows of `L`-runs of width ≤ 16, `LIMIT = 16` in `src/open.rs`) inside `S`, summed over held-out blocks. The primary's marked row is ignored, which changes at most one row a block.

### 4. Claims and checks (frozen)

- **Lemma (stable letter matching).** For any row set `S`, with `A = {r ∈ S : LF(r) ∉ S}` and `B = S ∖ LF(S)`, and any byte `c`: the `k`-th row of `S ∖ A` with `L = c` (in row order) maps under `LF` to the `k`-th row of `S ∖ B` with `F = c`. Proof in the record. A consequence follows. Given `S` with each row's phase, the spellings and both boundary rows of every field come from 36 stable counting passes over the member rows, with no gather into the block's table.
- **C1, exhaustive small cases:** on every cyclic text over 2 letters up to length 10 and over 3 letters up to length 7, every row set `S` (all subsets up to 2^10), the lemma's matching must equal `LF` on `S ∖ A`. Zero mismatches are required.
- **C2, held-out producer given membership:** on all 116 held-out blocks, the streaming producer is given the sorted `R_j` (and nothing else from the true walk). It must return every field's 36 bytes, its phase-0 (`$`) row and its phase-37 row, equal to the truth. Zero mismatches are required. It also checks **placement by key**: the phase-0 rows are exactly the `$` bucket `[C['$'], C['$'+1])`. A forward walk that reaches row `r` there takes the spelling indexed `r − C['$']` and continues at that field's phase-37 row, so placement needs no read-back.
- **C3, membership census** (held-out; the training blocks only reproduce totals). Per block:
  - fields, `|S|`, `V_S` and candidate rows;
  - the number of maximal row intervals of `S` in row order;
  - the distribution of `D(r)` and `D_F(r)` over member rows and over non-member candidate rows;
  - for each member row with `D(r) > 1`, a **witness**: a row `r'` of different membership or phase with `κ_{D(r)-1}(r') = κ_{D(r)-1}(r)`. The witnesses are counted and spot-checked by direct comparison of rotations.
  - Reproduction guard: the field count must be within 1% of 106,440 (the earlier grammar also admits `P` and `L` prefixes), and `V_S` within 5% of 4,192,731 (that class also counts the prefix). A larger difference is reported and explained before any verdict.

### 5. Routes for membership, and their paper cost (frozen)

The unit is one gather, an independent or dependent read of a row-indexed table entry. Dead-end row 25 measured one independent-gather round at about one four-lane walk visit, so one gather is costed as one Open visit. Streaming passes are reported separately, in items, not converted.

- **(a) Propagation from anchors.** Phase 1 is local (`L[r] = '$'`). `R_{j+1} = Ψ(R_j)` costs one gather per member row: `|S|`.
- **(b) Local certification by doubling.** A candidate row needs `F_{D(r)}`. Doubling gives `F_{2^t}` after `t` rounds, at one gather per still-undecided candidate row per round, plus one pointer composition per round. The optimistic cost is `Σ_candidates ⌈log₂ D(r)⌉` (pointer compositions not charged). The member rows' phases come with it.
- **(c) Intervals.** If `S` is a union of `m` row intervals, membership is `2m` boundaries. Reported as `m / |S|`. No producer for the boundaries is assumed.

**Decision rule (frozen):** let `M` be the cheapest route's paper cost, summed over held-out blocks.

- **PRODUCER** if `M ≤ 0.5 V_S`. A spelling producer then exists on paper at half of Open's field visits or less, and an engineering idea claim is opened.
- **OBSTRUCTION** if `M ≥ V_S` for routes (a) and (b), and route (c) has `m ≥ 0.25 |S|`. Membership then costs at least what Open already pays on those rows, and the record states it with its witnesses.
- **MARGINAL** otherwise. An exact handoff is recorded.

The obstruction claim is scoped to the model of section 5: membership information comes from links (`LF`/`Ψ` images) or from forward context. A sorting-based list ranking lies outside it and is named in the record, not priced.

### 6. Budget

Three active hours in this session, local CPU only. No timing runs, no workstation queue entries, no `src/` or `bench/` edits. Standard C++17 and Python's standard library.

---

<!-- RESULTS APPENDED BELOW THE FROZEN PROTOCOL -->
