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
## Results

Reproduce with `sh checker/run.sh WINDOWS_DIR WORK_DIR`, which takes about 6 minutes and needs C++17 and Python's standard library. It regenerates `data/` byte for byte; `data/SHA256SUMS` lists the files.

### Lemma (proved; C1 checked)

**Lemma.** Let `S` be any set of rows, `A = {r ∈ S : LF(r) ∉ S}` and `B = S ∖ LF(S)`. Then for every byte `c`, the `k`-th row of `S ∖ A` with `L = c`, in row order, maps under `LF` to the `k`-th row of `S ∖ B` with `F = c`.

*Proof.* `LF` restricted to the rows with `L = c` is an order-preserving bijection onto the `c` bucket `{s : F[s] = c}`: the standard LF property (bzip2's inverse uses exactly this). Restricting an order-preserving bijection to a subset gives an order-preserving bijection onto the image. `LF` maps `{r ∈ S ∖ A : L[r] = c}` into `S`, and so into `{s ∈ S : F[s] = c}`. Its image there is exactly `{s ∈ S ∖ B : F[s] = c}`, because every `s ∈ S ∖ B` is `LF(r)` for some `r ∈ S`, which then lies in `S ∖ A` and has `L[r] = F[s] = c`. Two finite chains with an order-preserving bijection between them are matched rank for rank. ∎

The lemma is the stable letter matching of an extended (multi-string) BWT (Mantaci, Restivo, Rosone, Sciortino 2007), stated here for any row set of an ordinary BWT. It has no contiguity condition. The interval theorem of #2597 is the case where `S` is an interval and first return takes several steps. Here first return takes one step on `S ∖ A`.

**C1** (`data/c1.txt`): 5,325 cyclic texts (every binary text up to length 10, every ternary text up to length 7) and 1,734,022 row sets. There were 0 mismatches for `LF_std` on all texts. On the 5,191 primitive texts there were 0 mismatches for the rotation map, which equals `LF_std` on all of them. **PASS.**

### Spelling and placement given membership (C2; checked on all held-out fields)

Given only the sorted phase sets `R_1, …, R_36`, the column `L` and its histogram, 36 stable counting passes give every field's 36 bytes, its `$` row and its end row. Each pass matches `R_j` by `L` to `R_{j-1}` by `F`, a 16-way stable partition of about 920 rows per block. Bytes are the `F` of each row, read from the bucket. The `$` row of `r ∈ R_1` is `C['$'] + rank_$(L, r)`, a prefix count. The end row is `Ψ` of each `R_36` row, one select per field. **No step gathers along a field.**

| held-out, 116 blocks | value |
|---|---:|
| fields (8-4-4-4-12 hex after `$`, in the RLE1 text) | 106,394 |
| spelling, `$` row or end row wrong | **0** |
| `$` rows outside the field grammar in the RLE1 text | 376 |

In the decoded held-out text there are 106,770 `$` bytes. Of these, 106,758 begin a GUID, 387 of those GUIDs hold a run of four equal bytes (RLE1 inserts a count byte, which breaks the grammar in `w`), and 12 `$` are something else: prices such as `$750,000`, and fields cut at a block's end. The checker does not apportion the 376 between these causes.

**Placement needs no read-back once the `$` bucket is the key.** Every field's `$` row lies in the contiguous bucket `[C['$'], C['$'+1])`, and on this workload all but 12 of 106,770 `$` bytes begin a GUID. A forward walk that reaches row `r` in that range (one range test) looks up entry `r − C['$']`. If it holds a spelling, the walk emits it and continues at that field's end row; otherwise it walks on as usual. GUIDs whose RLE1 text holds a count byte need the same construction over a grammar that admits it, which this check does not build. So the lead's "3.15 bytes read back from each end" is a pairing cost for unkeyed boundaries. With the bucket as key the pairing is free, and **placement is not where the cost lies.**

### Membership (C3)

| held-out, 116 blocks | value |
|---|---:|
| member rows `|S|` (phases 1..36) | 3,830,184 |
| Open's visits on them, `V_S` | 3,826,925 (99.91% of member rows) |
| `V_S` plus the `[QPL]\d+$` prefix | 4,190,704 (the guard's 4,192,731: −0.05%) |
| candidate rows (`F` hex or `-`) | 37,791,439 |
| maximal row intervals of `S`, `m` | 442,430 (`m/|S|` = 0.116; per block 0.075–0.216) |
| member rows certified by the free key `(L, F_1)` | 86,481 (2.26%) |
| member rows with a witness at depth `D(r) − 1` | 3,743,526 (every member row with `1 < D ≤ 64`; 0 bad) |

**Reproduction guards.** The field count (106,394) is 0.04% below 106,440. Here the grammar is matched in the RLE1 text, where GUIDs holding a run of four lose their shape (see C2), and the earlier class was counted on decoded bytes. `V_S` alone is 8.7% below the guard, outside the 5% band. The explanation is the class definition: `guid_hex` also counts the `[QPL]\d+$` prefix. Adding the prefix's Open visits (363,779) gives 4,190,704, within 0.05%, so the guard is met. Training reproduces the same way (4,518,629 against 4,521,776).

**Certification depth** (member rows; `(L, F_k)`, cumulative): 2.26% at `k = 1`, 5.85% at 2, 69.2% at 3, **96.13% at 4**, 99.96% at 8, and 177 rows above 64. The 96.1% at `(L, F_4)` and 100.0% at `(L, F_8)` of the context-clock record are reproduced exactly. Without `L` every depth shifts by about one. Among the 33,961,255 non-member candidates, 53.6% are excluded by `(L, F_1)`, and the rest need depth 2–4. The brute-force audit (`fields … audit`, one row in 997 against every row of its block) agrees with the RMQ depths on every sampled row.

**Witnesses.** For each of the 3,743,526 member rows with `1 < D(r) ≤ 64`, the checker exhibits a row of the same `L` byte and a different membership or phase that shares the first `D(r) − 1` bytes of its rotation. It verifies the shared prefix directly. So **membership is not a function of the data a run pass already has** (`L` and the bucket) for 97.7% of member rows. Deciding them needs forward context or links.

### Routes and the frozen verdict

| route (section 5) | held-out paper cost (gathers) | ÷ `V_S` |
|---|---:|---:|
| (a) propagation from the `$` anchors, `R_{j+1} = Ψ(R_j)` | 3,830,184 | **1.001** |
| (b) local certification by doubling, `Σ ⌈log₂ D⌉` over candidates (optimistic) | 33,361,734 | 8.72 |
| (b) with `F` only | 65,473,789 | 17.1 |
| (c) intervals | `m/|S|` = 0.116 (no producer assumed) | — |

`M` = 3,830,184 ≥ `V_S`, so the result is not PRODUCER. Routes (a) and (b) both cost at least `V_S`, but route (c) has `m/|S|` = 0.116 < 0.25, so the OBSTRUCTION condition fails on its third clause. **Verdict (frozen rule, applied once): MARGINAL**, with the exact handoff below.

### Exploration after the verdict: pricing route (c)'s boundaries (outside the frozen rule)

Membership in few intervals is only useful if something produces the boundaries. The one producer that reads nothing but the column refines contexts. A context of depth `k` is a maximal row range sharing `F_k`. Its range comes from its depth-`(k−1)` suffix by backward search, at two rank queries. A producer must materialise every context, or every `(L, context)` pair, that holds a candidate row and whose parent context is mixed. The checker counts them (`#explore` in `data/fields-heldout.tsv`):

| held-out | nodes | ÷ `V_S` |
|---|---:|---:|
| certification trie over `F_k` | 5,830,756 | 1.52 |
| certification trie over `(L, F_k)` | 5,788,295 | **1.51** |

At one gather per node (two rank queries are charged as one), the boundaries cost 1.5 times Open's own visits to the rows they classify. The few-interval structure is real, but it is a property of the hex contexts. Reaching it means walking the same contexts. This places route (c) above `V_S` too. Because it was counted after the verdict, it does not change the frozen verdict. It is recorded as the handoff's first fact.

### What this changes in the programme's picture

- **"Placement against spelling" becomes "membership against walk".** Spelling is 36 stable counting passes. Placement is a range test on the `$` bucket. Both are free of gathers once each member row's phase is known (proved; exact on 106,394 held-out fields). All the cost sits in membership.
- **What any producer must already have walked, in the stated model** (information from `L`, buckets, rank/select, `LF`/`Ψ` links and forward context): 97.7% of member rows have a witness that they are indistinguishable from a non-member or another phase by everything a run pass sees. The known ways to separate them cost, per member row: 1.001 gathers (propagation from the `$` anchors, which is the walk itself, restricted to the fields), 1.51 (context refinement to the interval boundaries) and 8.7 or more (doubling). Open pays 0.999 visits per member row (`V_S/|S|`). So Open on the GUID third is **already at the cheapest membership route found**, and that route is the walk.
- **Outside the model**, and not priced: sorting-based list ranking (independent-set contraction with radix passes), and any upstream stage that could deliver membership. No stage before the BWT inverse sees rows. The dead-end rows on independent gathers (about one visit per row) and wider lanes (four coupled lanes beat every wider or decoupled chase) bound what reordering the same gathers can buy.

### Handoff (exact)

A producer earns the engineering claim only if it delivers the phase sets `R_1..R_36` (or the 442,430 interval boundaries with phases) for at most 0.5 `V_S` = 1,913,463 gathers on the held-out blocks. The streaming spelling and keyed placement of C2 are then ready to consume it, already checked. Candidates not tried, in order of plausibility:

1. A **sorting-based** producer for the 37.8M candidate rows, priced in streaming passes against the walk's 3.83M gathers.
2. **Grammar-certified contexts.** A context such as digit-then-`A`..`F` is all-GUID on this workload, but nothing in the column proves it. Exactness would need a verifier: the counting passes of C2 fail visibly (a phase set of the wrong size) when membership is wrong, which may serve as one.
3. **Phase-synchronous anchors.** The anchors give about 920 independent chains a block, against Open's 16 anchors, but each chain still costs one gather per row. This only moves span, and the wider-lane dead-ends price that.

No engineering claim is opened, and no decoder, timing or queue entry changed.
