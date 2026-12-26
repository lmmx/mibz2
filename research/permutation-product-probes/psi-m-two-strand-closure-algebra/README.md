# Two-Strand & Terminating-L-Rank Algebra of $\Psi_m$

## 24 December correction and final disposition

**[Read the proved lower bound, scope and corrected evidence](BOUND.md).**
For q output queues and d ordinary consecutive pieces in g,
representing f and f∘g in one order requires at least
`q + max(q,d)` pieces in total. This is sharp when queue
membership is free. For the first and second returns, even the
best common chart at the observed queue counts costs 216.173
core-ms per x4 at the model band price. The paired walker can
afford 120.565 for 3%. The scoped STOP stands.

[Lean proof](Crossing.lean) · [replay](replay.sh) ·
[exact records](audit/price.txt) · [new reference](src/bounds.rs).
The old two-chunk command counted c00 alone. The old word filter
also missed equal concatenations with different cuts. The corrected
joined stream has 1,446 direct captures, 1,209 passing the old
shape predicate. The old 229-block results below describe the
c00 sample only. The corrected adjacent equal totals for x1 and
that sample are 74,019,076 and 122,417,620. The code now compares
the bytes of the marked quotient including a literal primary row.
The 23 December records are retained for comparison. Their
execution notes, uncompiled proof status, sample interpretation,
word counts and price estimates are superseded by the linked audit.

## Original investigation of 23 December

**Claim:** `permutation-product-discovery--psi-m-two-strand-closure-algebra`
**Mechanism:** `two-strand-band-composition-and-nonlit-quotient`
**Date:** 23 December 2026
**Verdict:** **PROVED STRUCTURAL LAWS + SCOPED OBSTRUCTION (STOP on constructor/consumer prototype).** Zero `src/` changes, zero i9 queue usage.

## Summary of Findings

Using the two-strand partition $S = S_{\mathrm{lit}} \sqcup S_{\mathrm{nl}}$ and the
terminating-$L$-bucket queue-rank chart $\pi_L : y \mapsto (L_S(y), q(y))$ (inverted by
`FlatQ`), this investigation explains the closure-decay law, generalizes `LiteralMonotone`
to all return words and powers, derives the exact `FlatQ_lit` bijection, prices both the
full non-literal quotient $\Psi_{S_{\mathrm{nl}}}$ and band-space literal composition, and
checks what survives on harder distinct Wikidata blocks (`m/n = 0.2194`, `1.73x` larger `m`).

### 1. Three Proved Theorems (`PROOFS.md`, `verify_theorems.py`, `EqualWordMonotone.lean.txt`)

Note: `lean`/`lake`/`elan` is not installed on this VM, so `EqualWordMonotone.lean.txt` is an
uncompiled Lean 4 draft specification, not a compiled library proof.

1. **Equal-Word Monotonicity (generalizes `LiteralMonotone`).**
   For any $L$, any $S$, any $j \ge 1$, and any $k < k'$ in $S$:
   $w_m^{(j)}(k) = w_m^{(j)}(k') \implies \Psi_m^j(k) < \Psi_m^j(k')$.
   - Exhaustive small-alphabet check: **0 violations** across 134,100 equal-word pairs
     (`alpha = 2, n = 2..7` and `alpha = 3, n = 2..6`).
   - Real corpora: **0 violations** across **74,077,376** pairs (Wikidata 233 Open) and
     **122,292,930** pairs (distinct 229 Open-shaped) for $j \in \{1, 2, 4, 8\}$.
   - Sharpness on real same-$F$, both-non-literal pairs (`[00]`) at $j = 1$:
     - same word: **0 descents** out of `4,590,533` (Wikidata) / `10,122,199` (distinct);
     - different word, same terminating `L`-byte: **48.93%** / **44.35%** descend;
     - different terminating `L`-byte: **51.05%** / **50.15%** descend.
   - Minimal counterexamples proving every hypothesis necessary are recorded in `PROOFS.md`.

2. **Chart-Crossing Subadditivity (explains closure decay in one line).**
   $\Psi_m$ is compact in the mixed chart $\pi_F \to \pi_L$ ($D_2(\Psi_m)$ = `2,566`/blk on
   Wikidata, `4,399`/blk on distinct; **44.4 and 44.9 rows/piece**). The transition map
   $\mathrm{id}_S : \pi_L \to \pi_F$ (`FlatQ`) has $D_1(\Psi_m)$ = `61,602`/blk (Wikidata) and
   `109,936`/blk (distinct). For any $f, g$:
   $$D_2(f \circ g) \le D_1(g) + D_2(f) - 1.$$
   Exhaustive check: **0 violations** across 305,916 checks. On real corpora, one crossing
   snaps $D_2(\Psi_m^2)$ straight to $D_1(\Psi_m)$:
   - Wikidata: $D_2(\Psi_m^2) = 62{,}082.8$ vs $D_1(\Psi_m) = 61{,}601.7$ (**1.008x**, 96.8% of upper bound);
   - Distinct: $D_2(\Psi_m^2) = 110{,}981.1$ vs $D_1(\Psi_m) = 109{,}935.8$ (**1.010x**, 97.1% of upper bound).

3. **Exact `FlatQ_lit` Bijection (corrects naive `FlatQ` indexing).**
   For every byte $a$, $\Psi_m$ is a strictly increasing bijection
   $S_{\mathrm{lit}} \cap F_S^{-1}(a) \xrightarrow{\sim} S_{\mathrm{bl}} \cap L_S^{-1}(a)$.
   Because `FlatQ[a]` interleaves $S_{\mathrm{bl}}$ and $S_{\mathrm{bnl}}$ (exits of non-literal
   edges ending in $a$), naive `FlatQ[a][rank_{S_lit, F}(k)]` fails (smallest witness:
   `L = (1, 0, 0), S = {1, 2}`). Checked exact on 149,328 small cases and 462/462 real blocks.

### 2. Side-by-Side Real-Corpus Census (462 Exact Blocks, `#![forbid(unsafe_code)]`)

Raw outputs: `results-wikidata.txt` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`,
233 Open blocks) and `results-distinct.txt` (`bench-data:prefix/wikidata-20261214/c00.bin,c01.bin`,
229 Open-shaped blocks with `n >= 4*m`, 208 non-Open skipped, 0 multicycle skipped).

| Quantity | Wikidata 233 Open (`m/n = 0.1267`) | Distinct 229 Open-shaped (`m/n = 0.2194`) |
|---|---:|---:|
| `n_total` / `m_total` / `mean_m/blk` | `209.70M` / `26.57M` / `114,024` | `206.09M` / `45.22M` / `197,446` |
| `Psi_m` / `^2` / `^4` / `^8` / `LF_m` descents | `0.797%` / `3.316%` / `25.554%` / `34.002%` / `27.012%` | `0.760%` / `3.634%` / `26.368%` / `36.421%` / `27.756%` |
| `D2(Psi_m)` pieces/blk (rows/piece) | `2,566.3` (`44.43` r/p) | `4,399.1` (`44.88` r/p) |
| `D1(Psi_m)` pieces/blk (rows/piece) | `61,601.7` (`1.85` r/p) | `109,935.8` (`1.80` r/p) |
| `D2(Psi_m^2)` pieces/blk (ratio to `D1`) | `62,082.8` (`1.008x`) | `110,981.1` (`1.010x`) |
| `D2(Psi_m^4)` / `D2(Psi_m^8)` pieces/blk | `74,836.6` / `82,123.7` | `138,747.2` / `155,396.9` |
| `[11]` literal pairs `D2`-contig / `D1`-contig | `99.333%` / `40.774%` | `99.365%` / `37.678%` |
| `cross_F` share of unforced descents (`t=2/4/8`) | `32.7%` / `80.1%` / `78.5%` | `24.1%` / `71.7%` / `68.6%` |
| `m_nl` (% of `m`, % of `n`, KiB/blk) | `4.89M` (`18.42%`, `2.33%`, `82.1 KiB`) | `10.65M` (`23.56%`, `5.17%`, `181.7 KiB`) |
| 256 KiB L2 fit: `edges` / `FlatQ` / `edges_nl` | `1/233` / `187/233` / `233/233` | `0/229` / `3/229` / `227/229` |
| 256 KiB 4-way L2 hit: `edges` / `nl_only` / `flatq+nl` | `73.22%` / `93.75%` / `90.42%` | `52.90%` / `93.68%` / `71.12%` |
| `Psi_{S_nl}` distinct words / dict KiB/blk | `4,191` (`174.3 KiB`, `4.7x` / `5.5x` Open) | `7,745` (`190.1 KiB`, `6.6x` / `7.6x` Open) |
| `Psi_{S_nl}` descents / `D2` rows/piece | `10.25%` / `3.70` r/p | `10.20%` / `3.26` r/p |
| Maximal `S_bnl` runs in `FlatQ` (rows/run) | `729.6/blk` (`28.79` r/run) | `1,122.9/blk` (`41.42` r/run) |
| Band-space `lit` mean hit target bands / `D1∩tgt` | `11.20` / `52.76` (`1.68` r/p) | `13.46` / `60.33` (`1.59` r/p) |
| Band-space zero-split (`1` tgt band) % of `m` | `1.54%` (`0.41%` if also `D1`-contig) | `1.86%` (`0.38%` if also `D1`-contig) |
| `BOTH-D1` (`lit→lit`, len≥2) % of `m` (r/p) | `24.71%` (`4.53` r/p, `1.45M` pieces) | `19.13%` (`3.53` r/p, `2.45M` pieces) |

### 3. Constructor-First Pricing Table (Why Every Bridge Stops Here)

| Mechanism | Abstract count removed | Realisation operations required from upstream data | Priced verdict |
|---|---|---|---|
| Band-space literal composition (`B_lit ∘ B'`) | `S_lit` rows (target `81.6%` / `76.4%` of `m`) | Intersect sorted `FlatQ[a]` slices with target bands **and** split at `D1` breaks (`59.2%` / `62.3%` break rate) | **STOP:** shatters to `52.8` / `60.3` pieces per lit band (`1.68` / `1.59` r/p; `12.9M` / `21.7M` pieces = `21.6x` / `21.5x` the `D2_word` band table). Zero-split + `D1`-contig is only `0.41%` / `0.38%` of `m`. |
| Full non-literal quotient $\Psi_{S_{\mathrm{nl}}}$ | `81.6%` / `76.4%` of chase hops; `edges` shrinks `445→82 KiB` / `771→182 KiB` (`93.7%` L2 hit) | Trace every `S_lit` chain through `edges` (or `FlatQ` + `F_S` + `S_bnl` rank) **plus** build a `4.7x` / `6.6x` larger dictionary (`174–190 KiB/blk`, spills L1) | **STOP:** tracing `S_lit` in row space pays the same random L2 miss rate (`73.2%` / `52.9%`) as chasing it in the consumer, while band-space construction fails above and dictionary grows `5.5x` / `7.6x`. |
| Direct `FlatQ` chase for `S_lit` (skip wiring `S_lit`) | Wiring of `S_lit` rows (`≤ 0.24` ns/row ceiling) | Per literal hop: need `a = F_S(k)` (binary search or `1 B/row` = `114–197 KiB`), `rank_{S_lit, F}(k)`, and `rank_{S_bnl, L}` (`730–1,123` runs/blk), or per-row `band_of[k]` (`2 B/row`) | **STOP:** `F_S + FlatQ + edges_nl` totals `~419 KiB/blk` on Wikidata (vs `445 KiB` `edges[0..m]`) and adds multiple dependent operations per hop vs one `u32` load. |

### 4. Closest Prior Work & What Changed

- `frontier/atlas/products/2026-12-22-closure-decay.md` and `docs/journal/2026-12-22-psi-closure-decay.md` (#3878): proved `LiteralMonotone` (the length-1 special case), measured `Psi_m^k` descents and `D1` pieces, and reconciled `D2_word` (`2,567.6/blk`) vs shipped (`3,553.0/blk`). This work proves the general Equal-Word Monotonicity Theorem, the Chart-Crossing Subadditivity Theorem (`D2(Psi_m^2) = 1.008x–1.010x D1(Psi_m)`), the exact `FlatQ_lit` bijection, the `cross_F`/strand descent decomposition, the full `Psi_{S_nl}` and band-space obstructions, and replicates all laws on 229 distinct Open-shaped blocks.
- `research/composition-probes/move-band-squaring/` (2 Dec): run-space band squaring lost `6.02–6.43x`. Here we show band-space composition still shatters even *after* Open's thick-strip elimination.
- `frontier/atlas/constructors/2026-12-22-pull-form-literal-pair.md` (#3878) and #3869: contracted `19.8%` of `m` (disjoint `A→B` pairs). Here we characterize the full `81.6%` / `76.4%` non-literal quotient and pinpoint why even an L2-resident `edges_nl` (`227/229` fit on distinct!) cannot beat its constructor and dictionary bill.

### 5. Reopen Only If

1. A new coordinate or upstream representation changes $\mathrm{id}_S : \pi_L \to \pi_F$ so `D1` breaks fall far below `59–62%` (escaping Theorem 2's chart-crossing bound), **or**
2. A representation of `Psi_{S_nl}` avoids both materialising the `174–190 KiB/blk` concatenated dictionary (e.g. spells `S_lit` chains from `F` without per-row `edges` chase) and tracing `S_lit` with random L2 misses.

## Reproduce

From this directory use `bash replay.sh` for the proof and frozen
evidence or `bash replay.sh --live` for the clean export and both
corpora. `bash archive.sh` reproduces the input issue at the earlier
head. See [inputs and commands](BOUND.md#reproduction-and-corrections-to-the-earlier-record).
