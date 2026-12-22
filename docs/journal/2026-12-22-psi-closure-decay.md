# 22 December 2026: what the retained first-return map Ψ_m actually looks like, and what it prices out

Owner direction: find a genuinely new combinatorial route to a large speedup, separate from 0.5.35, starting from the decoder and not from a list of mathematics. This is the checkpoint for the first pass: no production edits, no i9 queue work, release untouched. Harness and raw output: `research/explorations/psi-closure-decay/` (claim `explore--psi-closure-decay`).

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
