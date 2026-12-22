# 22 December 2026: what the retained first-return map Ψ_m actually looks like, and what it prices out

Owner direction: find a genuinely new combinatorial route to a large speedup, separate from 0.5.35, starting from the decoder and not from a list of mathematics. This is the checkpoint for the first pass: no production edits, no i9 queue work, release untouched. Harness and raw output: `research/explorations/psi-closure-decay/` (claim `explore--psi-closure-decay`).

**Update (last): §8 reconciles the band counts (4,876 replica vs 3,553 shipped) and integrates the reviewed Lean module into `research/lean-bwt`. Nothing new to pursue: the one avoidable piece it finds is worth 0.3–0.55 ms wall.**

**Update (later the same day): §7 asks whether the monotonicity makes plain wiring cheaper (no; ≤ 1.9 ms free ceiling) and corrects the baseline §6 priced against (S* wiring is about 0.294 ns per row, not 0.453). §6 follows up lead 1. The class lookup is eliminated and the patch still does not pay (net 1.5–1.9 ms wall, free ceiling 4.2 ms). STOP. The "17.26 ms" ceiling quoted below is in atlas-ms and counts stages the patch cannot save; see §6.5.**

**Verdict first.** After auditing the six named families against the 20–21 December records and re-measuring the one object they all depend on, nothing reaches the 15.25 ms gap (S* parent 99.13 ms → 83.88 ms) on its own. One lead stays alive with a named, cheap decisive test (a pull-form literal-pair patch, ceiling 17.3 ms free, credible net 0–5 ms). One quantity that looked like a lead (dead tape and survivor-first induction) prices out at about 1 ms wall and is closed. One new exact law (closure decay) explains in one table why every squaring, doubling and nesting route lost, and is the falsifier to bring to the next such proposal.

## 1. Where the decoder builds a thing and throws it away

Per block (233 Open blocks, Wikidata, ×1 corpus): n ≈ 900k rows, m ≈ 114k retained, 11.4k elimination steps, 3.5k sealed bands, 7.3k long spells but only ~276 distinct long words.

1. **Induction tape.** 2.22M puts, 35.9 MB of bytes, 68.7% never survive sealing (`2026-12-20-backward-observability.md` B4). Bytes are cheap here: 154 KB of puts per block is ~15 µs of copying against ~124 µs of elimination (11.4k × 10.86 ns). The cost is per step, not per byte, so a survivor-only constructor has a ceiling of roughly 10 core-ms ×4, about 1 ms wall. Closed again, now with a bound: lazy-DAG (N1–N2) and short-word inlining (M1–M3) were killed for the same reason.
2. **Every link is rewritten from a structure the earlier stages already hold in order.** Wiring writes `links[k] = (Ψ_m(k), code)` from per-byte rank queues Pass 1 already built (0.453 ns/row). Of the rows, 81.6% are 1-byte literals whose link is simply the next occurrence of their byte. Section 2 shows how much order that leaves.
3. **Rows described one at a time where the output wants a coarser object.** The chase and spell stage visit all m rows although 81.6% of them emit one byte and Open already merges literal runs by elimination. The only coarsening that is exact, local and has a proof is literal-pair contraction (`bipartite1Elim`, `bipartite1Elim_isTwoStepLitElim`). Section 3 re-prices it in the form the earlier price never considered.

## 2. The measurement: Ψ_m is one object with a closed-form disorder law

`research/explorations/psi-closure-decay/harness` builds the exact ground Ψ, the Open kept set (LIMIT = 16 thin runs + primary), the first-return map Ψ_m and return words on all 233 Open blocks, checks sum of word lengths = n and a single cycle on every block, and reports (`output-wikidata-233-open.txt`):

| map | descents | share of m | translation pieces | rows/piece | merge bits/row |
|---|---|---|---|---|---|
| Ψ_m | 211,711 | 0.797% | 14,353,190 | 1.851 | 9.84 |
| Ψ_m² | 881,007 | 3.316% | 16,499,213 | 1.610 | 11.92 |
| Ψ_m⁴ | 6,789,112 | 25.554% | 18,024,714 | 1.474 | 14.88 |
| LF_m = Ψ_m⁻¹ | 7,176,377 | 27.012% | 14,353,190 | 1.851 | 14.95 |

(m = 26,567,581 over 233 blocks; the Ψ_m row reproduces the 20 December census, 0.80% and 14.35M pieces.)

Three exact facts follow.

- **Closure decay.** Descent rate goes 0.80% → 3.3% → 25.6% under squaring, about ×4 per doubling, and the inverse is already at 27%. Near-monotonicity is a property of the forward map only, and it does not survive composition. That is the common cause of the 6× loss of band squaring and doubling (2 Dec), the pair-doubling kill in wiring, the nested-return STOPs and the "no wavefront going backwards" result. A proposal that needs Ψ_m^(2^j) to stay structured is falsified by this table before any code.
- **The literal-pair monotonicity theorem.** Two adjacent rows of one F-bucket that both emit a single byte never descend: 0 descents in 21,571,902 such pairs (assertion in the harness). All 193,479 in-bucket descents sit inside the 4,976,174 same-bucket pairs touching a non-literal row, where mixed literal/non-literal neighbours descend 46–52% of the time and two non-literal neighbours 2.3%. So the disorder lives entirely in the 18.4% of rows with return time above 1. This is what Bridge G's piecewise-linear index could not exploit: the breaks are at rows of a different class, not spread evenly.
- **Gather traffic under a k-order sweep is small.** Sweeping k in order and gathering Ψ_m[Ψ_m[k]] changes 64-byte line 10,953,014 times, 0.412 lines per row, against 0.0625 if perfectly dense and at least 1 for a random gather. A pass that composes Ψ_m with itself pays about 2.4 rows per fetched line. This is the number the 19 December atlas floor did not have.

## 3. Lead 1 (ranked first): pull-form literal-pair patch

**Claim in plain English.** Pick two disjoint sets of byte values, A and B. For every retained row u whose edge and whose successor v's edge each emit exactly one byte, with byte(u) ∈ A and byte(v) ∈ B, delete v and give u the edge to Ψ_m(v) emitting the two bytes byte(u) byte(v). Because A and B are disjoint, no deleted row is a source and no two neighbours are deleted. The tour emits exactly the same bytes in fewer hops.

**Worked block.** Tour rows s → a → b → c → d with edge bytes x, y, z, w, A ∋ y, B ∋ z. Edge a → b (y) and b → c (z) both literal, so b is deleted and the tour becomes s →(x) a →(y z) c →(w) d. Same text x y z w, one hop fewer. Awkward cases checked in the harness on all 233 blocks, each with three different start rows (row 0, middle, last): repeated cycles (single cycle checked before and after: hops = m′), the primary row (start row excluded from deletion), no thin-run order dependence (selection reads only edge bytes), exact output (byte-for-byte equal tour on every block, 233/233 and 3 starts, 0 failures).

**Result.** Frozen rule: partition learned on blocks 0–116 (|A| = 190, |B| = 66, no per-block fitting), applied to held-out blocks 117–232: m reduced by 19.69% (train 19.90%), reproducing the atlas 1-gram number (−19.3%) with an independent implementation. Pull-form traffic: gathering the class byte of v touches 0.22 lines per row; gathering Ψ_m[v] for eligible rows touches 0.43 lines per eligible row, 0.084 per row. Total gather traffic is 0.31 lines per m-row, roughly a third of one fetch per row. The chase itself pays at least one line per row.

**Closest prior attempt and what is different.**
- `2026-12-19-atlas-oracle.md` (#3768 and the oracle): the same contraction as a push, scattering from v-order into 256 write cursors. The floor was 1.94 ns/elim flat, 2.22 streaming, because thin L-runs shatter the writes (1.59–1.84 rows per run against 32.1 rows per band) and the bigram code changes with every run. The pull form has no runs: each u is read in order and patched in place, one write stream. The shattering argument does not apply to it.
- Row 101 (iterated Open contraction, 2.58–3.34× slower) re-ran elimination in Open space. This one operates on the wired links array.
- Atlas `FULL_*_RUNSPACE` (+11.4 ns/elim) is a push kernel in run space.

**Work it deletes.** Hops and codes: chase and spelling rows fall by 19.7%. Free ceiling is the atlas S_m, 17.26 ms for the 1-gram cut (break-even 0.650 ns per m-row; the Rank-3 gate at 0.5× is 0.325 ns per m-row). The 2-gram and oracle variants (S_m 22.95 and 32.36 ms) need F₂ or global cycle parity, which is not local, and are not pursued.

**Price.** No fusion credit is taken. In-place (no compaction, no relabelling), the pass reads Ψ_m[u] and the class byte of u, gathers the class byte of v, tests A/B, and for the 19.7% eligible rows gathers Ψ_m[v] and writes a patched link. Instruction counting, not measurement, puts that at roughly 0.45 ns for the scan plus 0.4 ns for the eligible work, about 0.85 ns per m-row, 1.3× break-even. Compacting and relabelling every kept row (a second full pass with a rank per target) is at least 1.0 ns per m-row. Both fail the gate and the unfused in-place form fails break-even. The only form not ruled out is the scan fused into the wiring write loop, where Ψ_m[u] is already in a register: about 0.45 ns per m-row, 0.69× S_m, a net of 5 ms at best, 0 at worst. That is an unmeasured fusion, so this lead is reported as conditional, not as a forecast.

**What changed since the STOP.** Memory traffic is no longer the argument: 0.31 lines per row is cheap. The binding cost is instruction count per m-row, which the STOP's scatter floor also was. So the STOP stands for every unfused form and what remains is one measurement.

**Next decisive test (needs the i9 queue, so not run here).** One kernel over the 233 real Ψ_m arrays: `ns per m-row` of the in-place scan (+ patch) with the A/B table folded into a packed class byte, byte-exact against the harness. Falsifier: more than 0.325 ns per m-row fails the Rank-3 gate; more than 0.65 kills it outright. If it passes, the second step is to fuse it into wiring and re-price against the S* parent with the overlap factor 0.1641.

## 4. Lead 2: survivor-only induction (closed, with a bound)

Closest prior: `B4` dead tape 68.7%, coherent-band merge 27.3%, `N1–N2` lazy DAG and `M1–M3` inline short words (all STOP, `2026-12-20-atlas-hill-climb.md`). Work it would delete: the 24.7 MB of puts that never survive. Price: that is ~106 KB per block, about 10 µs against 124 µs of elimination. Even a free survivor predicate recovers about 10 core-ms ×4, 1 ms wall, 0.3% of the remaining gap. No assumption changes; the records already said "only pays with zero extra work", this puts the number on it.

## 5. What is ruled out, and the assumption that would have to change

| family | closest record | exact reason | assumption that would have to change |
|---|---|---|---|
| move structures / r-index | 27 Oct, 2 Dec, gate 21 Dec | consumer visits a row per output byte; M arm 95.4 ms with a free constructor | a measured 32-lane service rate ≤ 0.3661 ns on i9 |
| near-monotone Ψ | Bridge G/A/I, rows 23/26/111 | breaks sit at the 18.4% non-literal rows, ~1.85 rows/piece; a compact form is not cheaper to read than 4 B | none: the flat link is the cheapest read |
| species / cut-and-glue | row 133, 170 | cut cocycle moves span, not work (0.71 ms) | a ×4 route with fewer blocks than cores |
| nested first returns | row 101, NestedRef | conservation (Σ\|r₂\| = \|B₁\|) and closure decay (§2) | none |
| lazy words | rows 100, 15, 160, L13-R | per-step cost, not per-byte (§1); demand-driven 5.5–8.3× slower | none |
| joint Pass 1 / induction | B3-fuse, L05-R, A6c | R4 missed by 1.2–1.95 ns per thin run, measured on older parents | re-measure against S*, not a new idea |

## 6. Falsifiers

- Lead 1: the fused scan above 0.325 ns per m-row on the i9; or an A/B cut that falls under 15% m on held-out Wikidata blocks (it is 19.69% now); or any byte mismatch in the harness.
- Closure decay: a corpus where Ψ_m² descents stay under 1%. The harness runs on any corpus pin.
- The monotonicity theorem: a single descent between two literal rows of one F-bucket. The harness asserts this on every pair.

## 7. Lean

The validity of the selection is already formal: `bipartite1Elim_isTwoStepLitElim` and `twoStepLitElim_valid` in `LeanBwt/TwoStepSelection.lean`. The new fact is the monotonicity theorem; statement only, not compiled (no Lean toolchain in this session):

```lean
theorem firstReturn_mono_of_lit {n : ℕ} (L : Fin n → α) [LinearOrder α] (S : Set (Fin n))
    (x y : Fin n) (hx : x ∈ S) (hy : y ∈ S) (hxS : lf L x ∈ S) (hyS : lf L y ∈ S)
    (hF : Fcol L x = Fcol L y) (hxy : x < y) :
    (lf L).symm x < (lf L).symm y
```

with `lf L` the stable permutation of `BWT.lean` and `monotone_FCol` supplying the bucket order; the proof is the stable-sort lemma, since both return times are 1.

## 8. Reproduce

```
PATH=$SHIM:$PATH python3 bench/wikidata.py build        # pins corpus sha 82f65ace…
cargo run --release --manifest-path research/explorations/psi-closure-decay/harness/Cargo.toml -- corpora/wikidata.bz2            # census
cargo run --release --manifest-path research/explorations/psi-closure-decay/harness/Cargo.toml -- corpora/wikidata.bz2 contract   # exactness + pull-form counts
```

Run from the repository root; both read `research/cost-map/results/block-costs.tsv` for the 233 Open ids.

## 6. Follow-up (22 December, later): the class lookup is gone, the patch still does not pay. STOP.

The owner asked for the pull-form literal-pair patch to be taken further, aimed at the class lookup rather than at the extra pass. Registered before any timing in `research/explorations/psi-closure-decay/PREDICTION.md` (commit b4b1abeb803). Everything below is in `research/explorations/psi-closure-decay/`; no file under `src/` changed, nothing was queued, the release is untouched.

### 6.1 The theorem, in Lean, with its exact hypotheses

`lean/LiteralMonotone.lean` compiles against `research/lean-bwt` (Lean 4.37.1, `lake env lean`), no `sorry`, axioms `propext`, `Classical.choice`, `Quot.sound` only. With `lf L` the backward map, Ψ = `(lf L).symm`, `firstReturn (lf L) S : Perm S` the retained map LF_m and Ψ_m its inverse:

- `psi_m_eq_psi_of_forward_literal`: if Ψ(k) ∈ S then Ψ_m(k) = Ψ(k). The first return of a row whose successor is retained is one step, so its return word is that row's one emitted byte.
- `psi_m_strictMono_on_literal_bucket`: for k < k′ in S with Ψ(k) ∈ S and Ψ(k′) ∈ S and the same F-bucket (`FCol` equal), Ψ_m(k) < Ψ_m(k′).
- `no_descent_between_adjacent_literals`: the contrapositive.

Hypotheses and what plays no part: S is arbitrary; the two rows must both be forward-literal (successor in S) and share an F-bucket; the primary row, thin or thick status and `mark` are not used; the alphabet needs a linear order. Strict monotonicity is the property the wiring queues already rely on (each bucket's literal sources are consecutive in an increasing queue slice). The deletion itself is the existing `bipartite1Elim` with its validity theorems `bipartite1Elim_isTwoStepLitElim` and `twoStepLitElim_valid` in `TwoStepSelection.lean`; independence comes from A ∩ B = ∅. The one new Lean fact is the monotonicity above. The census it explains (0 descents among 21,571,902 adjacent literal pairs) stays in §2 and in `output-wikidata-233-open.txt` as evidence for later representation searches: closure decay 0.80% → 3.3% → 25.6%, the 0.412 lines per row gather traffic, and the capped-partition table (|A| ≤ 64, |B| ≤ 64 keeps 19.69%).

### 6.2 How the class lookup disappears

Production wiring (`src/open/flatq.rs::wire_fwd_flatq_u16_avx2`) writes `edges[dst..dst+span]` from the contiguous slice `out[q..q+span]` of bucket a's increasing queue, one band at a time, all rows of a band sharing one code. So the class of the row at position v is a property of the band that covers v, fixed before any Ψ value is looked at, and the producer knows it when it writes the band. The construction:

1. Wire the B-byte buckets first, then the neutral bytes, then the A-byte buckets (a change of bucket loop order only). While wiring a literal band of a B byte, set the bits `[dst, dst+span)` of a band-level bitset `isB` (m bits, 14 KB on average, L1 resident).
2. Wiring an A-byte literal band, each 8-lane chunk already has its successors v in a register. Classification is one L1 bit gather on `isB`; the masked `edges[v]` gather and the arithmetic pair code `p0 + 64·ia[byte(u)] + ib[byte(v)]` (two 256-entry byte tables) run only for eligible lanes, then a blend. Because a literal code is the byte, `edges[v]` yields both Ψ(v) and byte(v). There is no dictionary and nothing is minted.
3. Only rows in B literal bands can die, so the chase anchors are drawn from rows with `isB = 0`. No dead bitmap is written. The start row's bit is cleared.

No gather from a class-byte array exists; the class acquisition is a bit read of a bitset the producer was writing anyway.

### 6.3 Against #3869 (drop composition, stopped)

| | #3869 | this patch |
|---|---|---|
| what is tested | every literal row at a drop, against a dynamic "target link already final" state | a static A/B partition, fixed by the band's byte |
| tests per absorption | 3.04 | 2.09 candidates per removal (41.1% of m are candidates, 19.7% die) |
| reads `edges[t]` | for each test | only for lanes already classified eligible |
| mints codes | yes (pair codes) | no (arithmetic code, 4,096 reserved entries per block) |
| class acquisition | read the target's state | one L1 bit gather on a bitset written while wiring B bands |

Still paid: one bit gather per candidate, one `edges[v]` gather per removal, the B-first loop order, the bitset build, and a 69 KB pair-word template copy per block. Avoided: the dynamic-state read, the per-literal-row test (3.04 → 2.09 per removal), and the minting.

### 6.4 Result against the registered prediction

Replica harness `wirepatch/` (the production band structure rebuilt from the exact state, production fill kernel shape, epoch handling simplified, the pair-code fit rule taken from `lanes::fits`). One pinned VM core, rounds rotated through five arms, paired per round, anchored to production wiring's 0.453 ns/row on the i9 as the atlas does. `wirepatch-wikidata-x1.txt`, `wirepatch-distinct.txt`.

| quantity | registered | Wikidata ×1, 233 Open blocks | distinct corpus, 2,682 Open-shaped blocks |
|---|---|---|---|
| exact output | 100% of blocks | 233/233, 699 tours (3 start rows each); `hops + eliminated = m` | 2,682/2,682, 8,046 tours; 850 non-Open-shaped blocks skipped (n/m < 4) |
| pair-code space fits beside `bits` | — | 0 overflow blocks | 0 overflow blocks |
| m reduction, frozen partition | ≥ 17% | 19.79% | 17.75% (stride-20 timed subset 17.65%) |
| wiring increment, i9-anchored | 0.33 (0.25–0.50), gate ≤ 0.325 | **0.242** (VM raw 0.373 ns/row = 0.531× replica wiring; 0.52–0.55× over four runs) | **0.196** (0.424×) |
| consumer-side net | ≥ 2 ms wall | **1.5 ms** (below) | **1.9 ms** (below) |

Where the 0.242 goes (paired, fraction of replica wiring × 0.453): B-first order and bitset build 0.088; L1 bit-gather classification 0.057; eligible patch (masked gather, code, blend) 0.097. The i9-sized cache replay of the `edges[v]` gathers (256 KiB L2): 42% leave L1, 14.6% leave L2 on Wikidata (0.029 per retained row), 25% on the distinct corpus (0.044). The L2 misses are what the VM cannot price; the distinct corpus is the worse case and the paired increment there was still lower.

### 6.5 The saving is smaller than §3 said

Two corrections to §3. First, the "17.26 ms" free ceiling was in atlas-ms (×1-corpus effective ms), not wall: wall = net × 0.416, so S_m is about 7.2 ms wall, not 17. Second, and larger: S_m is the saving of removing 19.3% of the rows *before the pipeline is built*, so it contains induction and wiring. The pull patch runs inside wiring, after induction, and wiring still writes all m rows. It can only remove the chase and spelling visits of the eliminated rows:

- Chase: 19.79% × 1.39 ns = 0.275 ns per retained row, assuming chase time scales with hops (not measured here).
- Spelling: measured on a replica of the production spelling loop (16-byte inline slots, long words by memcpy; `spell-literal-prefix` is never a default and is reported separately): 19.79% fewer codes, but only −4.9% on the clock on Wikidata (−0.102 ns/row on the VM, about −0.107 on the i9 scale) and −5.6% on the distinct corpus. Long-word copies and the per-code slot copy do not shrink in proportion to codes. With the non-default 4-literal fast path the patch is a regression (+11.4%): its coverage falls from 59.9% to 6.6% of codes, because pair codes are ≥ 256.

Free ceiling of this route: 0.275 + 0.107 = 0.382 ns per retained row = 4.2 ms wall (11.05 ms wall per ns per row). Net of the wiring increment: 0.382 − 0.242 = 0.140 ns/row = 1.5 ms wall on Wikidata; distinct 0.247 + 0.122 − 0.196 = 0.173 = 1.9 ms wall. Against a 15.25 ms gap that is 10–12%.

### 6.6 Verdict and the precise remaining cost

**STOP.** The class lookup is eliminated, and the wiring increment (0.45 → 0.24 ns/row) now passes the 0.325 gate, so the objection in the first checkpoint is answered. But the frozen rule's third condition (consumer-side net ≥ 2 ms wall) fails on both corpora, and the free ceiling (4.2 ms) is a fraction of the gap. No i9 kernel is queued. A second contraction round is not attempted, since the first does not pay for itself.

What remains, in ns per retained row: the wiring increment 0.242 against a post-wiring saving of 0.382. Reaching 2 ms wall needs an increment at or below about 0.20, i.e. cutting the construction by a further 0.04. The 0.088 spent on the order change and bitset build is the part that buys no elimination; that is the only visible target, and it is also the part the VM anchoring prices least reliably. Reopen only if one of these changes:

- a producer that already knows the B-band extents (so the bitset is free), which would cut about 0.09;
- a spelling inner loop whose cost scales with codes (a pair-code fast path), which would turn the 4.9% into most of the 19.8%, worth about 0.3 ns/row;
- a chase whose cost is measured, not assumed, to scale with hops.

Caveats: the replica's absolute wiring is slower than production's (0.70 vs 0.453 ns/row), so the i9 figures use a ratio and carry the assumption that the VM and i9 ratios agree; the chase saving is an assumption; the spelling replica does not include the real stage's other work; `interval_rle::edited_length` and `rle_meta` read the unpatched structure and would have to be told about it. The tests above are exact; the prices are an estimate, and none is an i9 measurement.

## 7. Follow-up: can the monotonicity make ordinary wiring cheaper? No paid application. STOP.

Owner direction after §6: accept the contraction STOP, keep the proof and exactness for review (`research/explorations/psi-closure-decay/REVIEW.md`), and ask whether the proved monotonicity and the producer-known band extents make plain wiring cheaper by turning a per-row step into one contiguous operation per band, with no row deleted and no pair code. No `src/` change, nothing queued, release untouched. Long-word spelling is left to the session already on it.

### 7.1 Corrections to what §6 priced against

- **Production wiring is not the `split-flatq` shape.** The 0.5.35 default is `worker-kernel-stack` + `retained-ranks` and does not enable `split-flatq` (`Cargo.toml` default list). The replica in `wirepatch/` rebuilds the research FlatQ16 layout. The shipped path is the chunked `OutQ16` reader with `wire-branchless` (Rank 7a, `src/open.rs` `wire_band_avx2`, span ≤ 16 in two `vpmaskmovd` stores), which cut wiring from 48.09 to 31.26 ms CPU-×4 (`2026-12-19-worker-kernel-stack.md` §3.5, `2026-12-20-atlas-hill-climb.md`).
- **So 0.453 ns per row is the pre-branchless price.** The S* price is about 0.294 ns per row (31.26/48.09 × 0.453), which is about 3.2 ms of wall for the whole stage at 11.05 ms wall per ns per row.
- **Effect on §6.** The patch increment is absolute work and does not shrink with a faster baseline: against a masked-tail baseline (0.672× the replica, §7.3) the anchored increment is 0.535/0.672 × 0.294 = 0.235 ns per row, the same as the 0.242 reported. The verdict stands; the replica baseline was simply slower than what ships.
- **Band mix: resolved in §8.** The replica bucketed bands by the source row's F-byte; the shipped seal buckets by the terminating byte (the target's L-byte). That definition gives the replica 4,876 bands per block (2.4× the shipped non-literal count), and the replica also merged literal continuations that the shipped seal keeps apart. Band-count-dependent replica figures in §7.3 (shares of bands, skip boundaries as a fraction of bands) are replica-specific; row-level facts (99.4% rank-contiguous literal pairs, 0 descents, 18.4% of rows in non-literal bands) are unchanged.

### 7.2 Closest prior work (read before building)

| prior | what it did | outcome |
|---|---|---|
| Rank 7a `wire-branchless` | masked two-store tail for span ≤ 16 in `ReaderOf::wire` | shipped in S*; wiring 48.09 → 31.26 ms |
| `a6c-wire-dissection` (27 Nov) | 40.6% of bands span < 8, 78.95% span < 32, branch cascades on each | the diagnosis Rank 7a answered |
| W1 width queues (`atlas/constructors/2026-12-20-carried-facts.md`) | separate fills for widths 1–3, 4–7, ≥ 8, resolved at seal (TicketWire, Lean) | consumer 0.63× (0.51× JCC32) locally, producer 1.17×, i9 full decode 98.310 → 98.539 ms (1.003), JCC32 1.00002: STOP |
| v9 pre-shifted wire, FlatQ `ZeroEvac`, `F1b` | pre-shifted codes, evacuation, flat queues | closed or rolled into the above |
| claim `hot-loop-chain-wiring` | critical-path screen of the wiring loop, ≥ 4 variants | open; hot-loop territory, left to it |

### 7.3 What the data says

Measured on the replica (one pinned VM core, per-block minimum of 7 interleaved repetitions, exact on every block), `wiring-ceiling-wikidata.txt` and `wiring-ceiling-distinct.txt`.

- **Per-row work is already contiguous.** Every band is filled by one widen-and-OR over `edges[dst..dst+span]`. The only per-row loop is the scalar tail for span < 4, which is 54.7% of bands and 3.5% of rows. A masked single store for span ≤ 8 (what Rank 7a is) takes the replica to 0.672× on Wikidata (0.668–0.695 over four runs) and 0.601× on the distinct corpus: it re-derives the shipped fix, it is not new.
- **Monotone is not contiguous, but it is nearly so.** Among 21,571,902 source-adjacent literal pairs in one bucket (no descents, by the theorem), 99.4% advance the queue rank by exactly one; 0.6% skip forward (mean skip 11.6 ranks, 35% of them by exactly one). So literal bands are already maximal: they break at non-literal rows, not at literal skips. The skips are 129k boundaries, about 11% of replica bands. Merging across them cannot be one vector fill (the skipped ranks belong to other rows), and even a free merge is about 6% of replica wiring, about 0.2 ms wall.
- **The remaining band cost is non-literal.** 78.8% of replica bands are non-literal and carry 18.4% of rows; their targets are exactly the non-monotone part (every descent in the census involves one). The theorem says nothing about them, and producer-known B-band extents do not reduce them.
- **Floor.** One contiguous widen per bucket (wrong placement, same bytes moved sequentially) costs 0.309× the replica on Wikidata and 0.251× on the distinct corpus. Relative to the masked tail that is 0.46× and 0.42×. So even a layout that made all dispatch and placement free would remove at most 54–58% of S* wiring: about 1.8–1.9 ms wall of the 3.2 ms stage. No layout reaches the floor, because placement of 3.5–4.9k translation pieces is the permutation.
- **What W1 adds.** The nearest family that did cut the consumer by 37–49% locally returned nothing at full decode, because the work moved to the seal clock and the transfer loss held (sensitivity: 0.425 ns per interval left to clear against a measured 0.483 issue cost). A route here would have to remove producer cost too; the extents the producer holds make a ticket, which is what W1 already issues.

### 7.4 Verdict

**STOP.** The monotonicity gives no further paid application to ordinary wiring: the per-row step is already one contiguous fill per band, the cheap tail fix already ships, the literal side is already maximal, and the free ceiling for any wiring-internal change is under 2 ms wall (≤ 1.8–1.9 ms), before W1's observed transfer loss. Contraction is not reopened: no materially different producer deletes the 0.088 ns per row of order-and-bitset cost, and the RLE metadata (`interval_rle::edited_length`, `rle_meta`) is still unresolved.

### 7.5 The closure-decay design rule (also recorded in `frontier/atlas/products/2026-12-22-closure-decay.md`)

1. Near-monotonicity belongs to the forward retained map and, exactly, to forward-literal pairs of one bucket (zero descents, now proved). It does not survive composition: descents are 0.80% (Ψ_m), 3.3% (Ψ_m²), 25.6% (Ψ_m⁴), and 27.0% for the inverse LF_m, about ×4 per squaring, while rows per translation piece fall only 1.85 → 1.61 → 1.47.
2. So a representation should use at most one composition step, and only across a forward-literal factor; any step over a non-literal row pays a merge at about +2–3 bits per row per doubling.
3. Prefer the forward (pull) direction, which sees the monotone side; the inverse and push forms see 27% descents.
4. Gain from monotonicity is order, not contiguity: it licenses streaming and merging of two sorted sequences, not a fused vector fill, unless the skip rate is low. It is 0.6% for literals and unbounded for non-literals.

## 8. Reconciling 4,876 with 3,553 bands, and landing the Lean module

Owner direction after §7: reconcile the band counts on exact shipped 0.5.35 inputs, split literal and non-literal and before and after sealing, name the transformation, correct the definitions, integrate the Lean theorems through independent review, and reopen performance work only if the reconciliation exposes substantial new avoidable work. No `src/` change in the repository, nothing queued, release untouched. Receipt: `research/explorations/psi-closure-decay/shipped-bands/`.

### 8.1 Method

An instrumented copy of the 0.5.35 sources (worktree of `origin/master` `decf98cffda`, whose `src` equals the py-0.5.35 tag; the patch is `shipped-bands/instrumentation.patch`, scratch only) decodes the Wikidata corpus (SHA-256 `82f65ace…`) and the distinct corpus (`cfa7f4a4…`) in the default build, retained-ranks route. At the three seal sites that push a `Band` it counts pushes, node starts, bucket-split pushes, literal pushes (`code < 256`) and pushes that continue the previous band; after the rank cursors are built it logs one row per Open block. Block counts and `m` match the cost-map TSV on 233/233 blocks, and the logged band count equals the cost map's `bands` on 233/233.

### 8.2 What sealing does

| per Open block (mean) | Wikidata (233) | distinct (2,936) |
|---|---|---|
| live nodes entering the seal | 3,502.6 (1,920.1 literal) | 5,371.4 (2,306.3 literal) |
| + bucket-split pushes | 50.5 | 71.8 |
| = sealed bands = what wiring iterates | **3,553.0** | **5,443.3** |
| literal bands (`code < 256`) | 1,969.9 (55.4% of bands, 81.6% of rows) | 2,377.3 (76.8% of rows) |
| non-literal bands | 1,583.1 | 3,066 |
| adjacent literal bands that continue the previous one | **918.4** (25.8% of bands) | 728.0 (13.4%) |
| adjacent equal-code non-literal | 10.3 | 13.8 |

Before sealing there are 3,502.6 nodes; after, 3,553.0 bands. The seal is a node ∩ terminating-byte-bucket split and nothing else: it adds 50.5 splits and coalesces nothing, so adjacent literal nodes stay separate bands (a literal node's code is its byte, equal to its neighbour's whenever they share a bucket).

### 8.3 Which transformation makes the replica differ

The replica census (`band_census`) walked rows in F-order and cut a band wherever the **source** F-bucket or the queue rank broke. Shipped bands are cut by the **terminating** byte (the last byte of the return word = the L-byte of the target). Definitions compared against the shipped log (`shipped-bands/replica-band-definitions.txt`, per block mean):

| definition | bands | literal | non-literal |
|---|---|---|---|
| shipped | 3,553.0 | 1,969.9 | 1,583.1 |
| R: F-bucket of the source, rank-consecutive (the §7 replica) | 4,876.4 | 1,033.1 | 3,843.3 |
| D2: L-bucket of the target, queue-rank-consecutive, equal-code runs merged | 2,567.6 | 1,051.5 | 1,516.2 |
| D1: L-bucket, integer-consecutive target (too strict) | 61,602 | 55,267 | 6,336 |

Two separate differences, both exact in the means: (i) D2's literal count plus the 918.4 uncoalesced literal continuations is 1,969.9, the shipped literal count to the digit; so, in the means, production's literal bands are D2's with the continuations left unmerged. (ii) R has 2.4× the shipped non-literal bands because it buckets by the wrong byte; D2's non-literal count is within 4.2% of shipped; the 67 bands per block of difference are of the order of the 50.5 bucket splits plus the 10.3 equal-code pairs D2 merges, which I did not decompose exactly. No per-block exact match was expected or found (0/233 for every definition; they are different partitions).

### 8.4 Corrected definitions

- **Band** = (live node after elimination) ∩ (terminating-byte bucket). Literal iff the node's word is empty (code = the byte). Adjacent bands are never coalesced. Count in a block ≈ nodes + bucket splits.
- The cost map's `bands` column already is this quantity; no number in it changes. The wiring stage page now says so and carries the split (literal 55.4% of bands, 81.6% of rows).
- `17.0 ns/band` was fitted before `wire-branchless` (Rank 7a), which shipped and cut wiring 48.09 → 31.26 ms CPU×4. It is a regression coefficient for the pre-branchless kernel and is not a marginal price in S*. Direct measurement on the shipped kernel below.
- The §7 replica band-share figures (54.7% of bands span < 4, 78.8% non-literal, skip boundaries ≈ 11% of bands) belong to definition R and must not be read as production shares; the row-level results stand.

### 8.5 The one avoidable piece, priced

Closest prior: B4's `27.26%` mergeable bands (`2026-12-20-backward-observability.md`; `mergeCoherentBands`, Lean `InductionWiring.lean`) and its free-ceiling run `B4-band-merge` (−1.43%, FAIL at 17 ns/band), and J1–J4/W1–W3 (dst-order wiring, STOP). The 25.8% here is the same population (adjacent same-code bands) re-measured on the shipped seal; what differs is the price. Timing: the shipped `wire_fwd_edges` kernel, inside the instrumented decode, once with the shipped bands and once with the continuations merged, per-block minimum of 7 interleaved repetitions, one pinned core, edges asserted byte-identical.

| corpus | ns/row shipped → merged | removed bands | ns saved per removed band | wall at 10 threads (×4 copies) |
|---|---|---|---|---|
| Wikidata, 233 blocks | 0.222–0.245 → 0.193–0.212 (two runs) | 214k of 828k | 3.5–4.0 | about 0.3 ms |
| distinct, 2,936 blocks | 0.334 → 0.305 | 2.14M of 15.98M | 8.1 | about 0.55 ms |

So merging is real (13% / 9% of the wiring kernel) but small: roughly 0.4–0.6% of the 99.13 ms parent, against a gap of 15.25 ms. It is also gross: the seal would have to detect each continuation (previous band in the same bucket, equal code, `dst` contiguous) in the push path, which costs about as much per band as the saving (a handful of instructions against 3.5–4 ns); the VM timing is warm-cache and single-core. Net expected ≈ 0, and any production version would also need to keep `interval_rle` metadata and the band cursors consistent. **STOP; recorded as an accounted cost, not a lead.** The corrected per-band price (3.5–8 ns, not 17) also lowers every earlier ceiling that charged 17 ns to a removable band, which makes those ceilings smaller still, not larger.

### 8.6 Lean integration

`research/lean-bwt/LeanBwt/LiteralMonotone.lean` is the library copy (`module`, `public import LeanBwt.MathBridges` and `LeanBwt.TwoStepSelection`, one new root import in `LeanBwt.lean`). An independent reviewer, given the code and not the conclusion, rebuilt it (`lake build LeanBwt.LiteralMonotone` and the whole root, 1,891 jobs: no warnings, no `sorry`/`admit`/`native_decide`, axioms exactly `propext`, `Classical.choice`, `Quot.sound`), re-derived the direction conventions from `lf`, `firstReturn` and `FCol`, and brute-forced the statement with an independent Python model of `lf`/`Ψ_m` over all columns and all sets S (3 letters to length 8, 4 letters to length 7, 2 letters to length 9; up to 1.67M hypothesis-satisfying pairs at one size): 0 violations. Dropping equal `F`, or either forward-literal hypothesis, gives descents (smallest: `L = (0,1,0)`, `S = {1,2}`; `L = (1,0,0)`, `S = {0,1}`), so no hypothesis is redundant. One change was requested and made: the docstring of `no_descent_between_adjacent_literals` said "adjacent" and the journal called it a contrapositive; it is a restatement of strict monotonicity with no adjacency hypothesis. The name is kept (cited in the atlas and stage page). The exploration copy is now marked a frozen snapshot. The three theorems are rows in the wiring stage page's Lean table.

### 8.7 Reopen conditions

None added. §6 and §7 reopen conditions stand, except that the one about the band mix is discharged (§8.3).
