# 23 December 2026: Two-strand & terminating-L-rank algebra of $\Psi_m$ — why closure decay happens, and what survives on distinct Wikidata blocks

> **Correction, 24 December.** [The sharp common-order bound and
> checked replay](../../research/permutation-product-probes/psi-m-two-strand-closure-algebra/BOUND.md) supersede the sample, equality,
> Lean status and price notes below. The former distinct result
> came from c00 alone. The joined c00..c03 stream yields 1,446
> direct captures. On the original 233 + 229 blocks there are
> 196,436,696 equal adjacent word pairs across the four powers,
> with no reversals. The original STOPs stand within their scope.
> At the observed queue counts, two separately charged full maps
> require at least 14,373,214 intervals on Wikidata x1.

## Historical record

**Claim:** `permutation-product-discovery--psi-m-two-strand-closure-algebra` (`two-strand-band-composition-and-nonlit-quotient`).
**Scope:** mathematical discovery, exact census on 462 real blocks (233 benchmark Open Wikidata + 229 distinct Open-shaped Wikidata), and constructor-first obstruction pricing. Zero `src/` edits, zero i9 queue usage. Full proofs, counterexamples, and raw outputs: [`research/permutation-product-probes/psi-m-two-strand-closure-algebra/`](../../research/permutation-product-probes/psi-m-two-strand-closure-algebra/). Atlas receipt: [`frontier/atlas/products/2026-12-23-two-strand-closure-algebra.md`](../../frontier/atlas/products/2026-12-23-two-strand-closure-algebra.md).

## Question

Starting from [closure decay](2026-12-22-psi-closure-decay.md), [whole-span floors](2026-12-19-whole-span-representation.md), and [decoder algebra](2026-12-20-decoder-algebra.md):

1. What is the **exact algebraic cause** of closure decay ($\Psi_m: 0.80\% \to \Psi_m^2: 3.3\% \to \Psi_m^4: 25.6\% \to \Psi_m^8: 34.0\%$, $\mathrm{LF}_m: 27.0\%$)?
2. Does `LiteralMonotone` generalize to non-literal sealed bands and arbitrary powers $\Psi_m^j$?
3. Can the literal strand $S_{\mathrm{lit}}$ (`81.6%` of $m$ on Wikidata, `76.4%` on distinct) be eliminated **in band space** (not row space!) or via the full non-literal quotient $\Psi_{S_{\mathrm{nl}}}$ (`82.1 KiB/blk` on Wikidata, `181.7 KiB/blk` on distinct), or read directly from `FlatQ` (`2 B/row`) without wiring `S_lit`?
4. What structure survives on the harder distinct Wikidata blocks (`m/n = 0.2194`, `1.73x` larger `m`)?

## Three exact theorems

1. **Equal-Word Monotonicity (generalizes `LiteralMonotone`).**
   For any $L$, any $S$, any $j \ge 1$, and any $k < k'$ in $S$:
   $w_m^{(j)}(k) = w_m^{(j)}(k') \implies \Psi_m^j(k) < \Psi_m^j(k')$.
   Proof is a $T$-step induction using $F(r) = L(\Psi(r))$ and strict monotonicity of $\Psi$ on $F$-buckets.
   - Exhaustive check: **0 violations** across 134,100 equal-word pairs (`alpha=2, n=2..7`; `alpha=3, n=2..6`).
   - Real corpora: **0 violations** across **74,077,376** pairs (Wikidata 233 Open) and **122,292,930** pairs (distinct 229 Open-shaped) for $j \in \{1, 2, 4, 8\}$.
   - On same-$F$, both-non-literal pairs (`[00]`) at $j=1$: **0%** descend when words match (`4.59M` / `10.12M`), **48.9% / 44.4%** descend when words differ but terminating $L$ matches, **51.1% / 50.2%** when terminating $L$ differs. The exact invariant is equal emitted word, not forward-literalness or terminating $L$.

2. **Chart-Crossing Subadditivity (the one-line cause of closure decay).**
   Let $\pi_F$ be row-index coordinates and $\pi_L : y \mapsto (L_S(y), q(y))$ terminating-$L$ queue-rank coordinates (`FlatQ`). Write $D_1$ for integer-consecutive pieces ($\pi_F \to \pi_F$) and $D_2$ for queue-rank-consecutive pieces ($\pi_F \to \pi_L$). Then for any permutations $f, g$:
   $$D_2(f \circ g) \le D_1(g) + D_2(f) - 1, \qquad D_1(f \circ g) \le D_1(g) + D_1(f) - 1.$$
   Exhaustive check: **0 violations** across 305,916 checks. $\Psi_m$ is compact from $\pi_F$ to $\pi_L$ (`2,566`/blk Wikidata, `4,399`/blk distinct; **44.4 / 44.9 rows/piece**), whereas the transition map $\mathrm{id}_S : \pi_L \to \pi_F$ (`FlatQ`) has `61,602`/blk (`109,936`/blk distinct) breaks (**1.85 / 1.80 rows/piece**). One squaring crosses $\mathrm{id}_S$ once and snaps $D_2(\Psi_m^2)$ directly to $D_1(\Psi_m)$:
   - Wikidata: `62,082.8` vs `61,601.7` (**1.008x**, 96.8% of the upper bound).
   - Distinct: `110,981.1` vs `109,935.8` (**1.010x**, 97.1% of the upper bound).

3. **Exact `FlatQ_lit` Bijection (correcting naive `FlatQ` indexing).**
   $\Psi_m$ restricts to a strictly increasing bijection from $S_{\mathrm{lit}} \cap F_S^{-1}(a)$ to $S_{\mathrm{bl}} \cap L_S^{-1}(a) = \mathrm{FlatQ}[a] \setminus S_{\mathrm{bnl}}$. Naive `FlatQ[a][rank_{S_lit, F}(k)]` fails because `FlatQ[a]` interleaves `S_bnl` (exits of non-literal edges ending in `a`), with minimal counterexample `L = (1, 0, 0), S = {1, 2}`. Checked exact on 149,328 small cases and 462/462 real blocks.

## What happens to the three candidate bridges (constructor-first verdict: STOP)

1. **Band-space literal composition (`B_lit ∘ B'`).** Every literal `D2_word` band shatters into `52.76` (Wikidata) / `60.33` (distinct) `(D1 ∩ target)` pieces (`1.68` / `1.59` rows/piece) because `59.2%` / `62.3%` of adjacent literal pairs break `D1`. Zero-split + `D1`-contiguous literal bands cover only **0.41% / 0.38% of `m`**. Even `BOTH-D1` (`lit→lit`, len≥2) covers `24.71%` / `19.13%` of `m` at `4.53` / `3.53` r/p (`1.45M` / `2.45M` new band ops). **STOP.**
2. **Full non-literal quotient $\Psi_{S_{\mathrm{nl}}}$.** Strikingly, `edges_nl` stays inside 256 KiB L2 on **233/233** Wikidata blocks (`82.1 KiB/blk`, `93.75%` L2 hit) **and 227/229 distinct blocks** (`181.7 KiB/blk`, `93.68%` hit — while `edges[0..m]` collapses to `0/229` fit and `52.90%` hit, and `FlatQ` collapses from `187/233` to `3/229`!). `S_bnl` runs even *lengthen* on distinct (`28.8 → 41.4` rows/run). However, $\Psi_{S_{\mathrm{nl}}}$ pays a `4.7x` / `6.6x` dictionary explosion (`174.3` / `190.1 KiB/blk`, spilling L1), and without a band-space shortcut its constructor must trace all `S_lit` rows in row space — paying the same random L2 miss rate as chasing them. **STOP.**
3. **Direct `FlatQ` chase for `S_lit`.** Avoids wiring `S_lit` (`≤ 0.24` ns/row ceiling), but needs `F_S(k)` + `rank_{S_lit, F}(k)` + `rank_{S_bnl, L}` (or `band_of[k]`), totaling `~419 KiB/blk` on Wikidata (vs `445 KiB` `edges[0..m]`) and multiple dependent lookups per literal hop instead of one `u32` load. **STOP.**

## Exactness & Lean status

- `verify_theorems.py`: 0 violations (`alpha=2, n=2..7`; `alpha=3, n=2..6`) plus minimal counterexamples proving every hypothesis of Theorem 1 is necessary and illustrating the multi-cycle pure-literal edge case for $\Psi_{S_{\mathrm{nl}}}$.
- `src/main.rs` (`#![forbid(unsafe_code)]`): exact reproduction of `psi-closure-decay` totals on all 233 Open Wikidata blocks (`n = 209,697,662`, `m = 26,567,581`, `Psi_m desc = 211,711`, `D1 = 14,353,190`, `D2w = 2,567.6/blk`) and full replication on 229 distinct Open-shaped blocks (`c00.bin, c01.bin`).
- `EqualWordMonotone.lean.txt` is an uncompiled Lean 4 draft specification (no Lean/Lake/elan toolchain installed on this VM).
