# Two-strand & terminating-L-rank algebra of $\Psi_m$: equal-word monotonicity, chart-crossing closure decay, and non-literal quotient obstruction

> **Correction, 24 December.** [The sharp common-order bound and
> checked replay](../../../research/permutation-product-probes/psi-m-two-strand-closure-algebra/BOUND.md) supersede the sample, equality,
> Lean status and price notes below. The former distinct result
> came from c00 alone. The joined c00..c03 stream yields 1,446
> direct captures. On the original 233 + 229 blocks there are
> 196,436,696 equal adjacent word pairs across the four powers,
> with no reversals. The original STOPs stand within their scope.
> At the observed queue counts, two separately charged full maps
> require at least 14,373,214 intervals on Wikidata x1.

## Historical record

**Operation:** proved structural laws and exact census (`verify_theorems.py`, `#![forbid(unsafe_code)]` Rust harness) — **no** production code, **no** decoder speed claim. **Disposition:** **STOP** on band-space literal composition, full non-literal quotient $\Psi_{S_{\mathrm{nl}}}$, and direct `FlatQ` chase for `S_lit`. Extends [closure decay](2026-12-22-closure-decay.md).

**Claim:** `permutation-product-discovery--psi-m-two-strand-closure-algebra`. **Mechanism:** `two-strand-band-composition-and-nonlit-quotient`. **Evidence:** [`research/permutation-product-probes/psi-m-two-strand-closure-algebra/`](../../../research/permutation-product-probes/psi-m-two-strand-closure-algebra/) (`PLAN.md`, `PROOFS.md`, `EqualWordMonotone.lean.txt` [uncompiled draft — no Lean toolchain on VM], `verify_theorems.py`, `src/main.rs`, `results-wikidata.txt`, `results-distinct.txt`).

## Theorems

Let $S \subseteq \mathrm{Fin}\,n$ ($|S| = m$) be arbitrary, $\Psi_m$ the first-return map of $\Psi = \mathrm{LF}^{-1}$ on $S$, $S = S_{\mathrm{lit}} \sqcup S_{\mathrm{nl}}$ ($\tau = 1$ vs $\tau \ge 2$), $S_{\mathrm{bl}} \sqcup S_{\mathrm{bnl}}$ (backward-literal vs non-literal exits), $\pi_F$ row-index coordinates, and $\pi_L : y \mapsto (L_S(y), q(y))$ terminating-$L$ queue-rank coordinates (`FlatQ`). Write $D_1(p)$ for integer-consecutive pieces ($\pi_F \to \pi_F$) and $D_2(p)$ for queue-rank-consecutive pieces ($\pi_F \to \pi_L$).

1. **Equal-Word Monotonicity** (`PROOFS.md` Theorem 1; generalizes `LiteralMonotone`). For any $j \ge 1$ and $k < k'$ in $S$: $w_m^{(j)}(k) = w_m^{(j)}(k') \implies \Psi_m^j(k) < \Psi_m^j(k')$. Checked: **0 violations** on 134,100 exhaustive small cases (`alpha=2, n=2..7`; `alpha=3, n=2..6`) and **0 / 196,370,306** real pairs across 462 blocks ($j \in \{1, 2, 4, 8\}$). On real same-$F$, both-non-literal pairs (`[00]`) at $j=1$: **0%** descend when words match (`4.59M` / `10.12M` pairs), **48.9% / 44.4%** descend when words differ but terminating $L$ matches, **51.1% / 50.2%** when terminating $L$ differs. Minimal counterexamples prove every hypothesis necessary.
2. **Chart-Crossing Subadditivity** (`PROOFS.md` Theorem 2). For all permutations $f, g$ on $\mathrm{Fin}\,m$, $D_2(f \circ g) \le D_1(g) + D_2(f) - 1$ and $D_1(f \circ g) \le D_1(g) + D_1(f) - 1$ (**0 / 305,916** exhaustive violations). One composition crosses the fragmented chart transition $\mathrm{id}_S : \pi_L \to \pi_F$ (`FlatQ`), snapping $D_2(\Psi_m^2)$ directly to $D_1(\Psi_m)$ (**1.008x** Wikidata, **1.010x** distinct; 96.8% / 97.1% of the upper bound).
3. **Exact `FlatQ_lit` Bijection** (`PROOFS.md` Theorem 3). $\Psi_m$ maps $S_{\mathrm{lit}} \cap F_S^{-1}(a)$ strictly increasingly onto $S_{\mathrm{bl}} \cap L_S^{-1}(a) = \mathrm{FlatQ}[a] \setminus S_{\mathrm{bnl}}$. Naive `FlatQ[a][rank_{S_lit, F}(k)]` fails because `FlatQ[a]` interleaves $S_{\mathrm{bnl}}$ (minimal witness: $L = (1,0,0), S = \{1,2\}$). Checked: 149,328 small cases + 462/462 real blocks exact.

## Exact comparison: benchmark Wikidata vs harder distinct Wikidata

| Metric | Wikidata 233 Open (`m/n = 0.1267`) | Distinct 229 Open-shaped (`m/n = 0.2194`) |
|---|---:|---:|
| `Psi_m` / `^2` / `^4` / `^8` / `LF_m` descents | `0.797%` / `3.316%` / `25.554%` / `34.002%` / `27.012%` | `0.760%` / `3.634%` / `26.368%` / `36.421%` / `27.756%` |
| `D2(Psi_m)` (r/p) vs `D1(Psi_m)` (r/p) | `2,566.3` (`44.43`) vs `61,601.7` (`1.85`) | `4,399.1` (`44.88`) vs `109,935.8` (`1.80`) |
| `D2(Psi_m^2)` (ratio to `D1(Psi_m)`) | `62,082.8` (`1.008x`) | `110,981.1` (`1.010x`) |
| `[11]` lit pairs `D2`-contig / `D1`-contig | `99.333%` / `40.774%` | `99.365%` / `37.678%` |
| `cross_F` share of unforced descents (`t=2/4/8`) | `32.7%` / `80.1%` / `78.5%` | `24.1%` / `71.7%` / `68.6%` |
| `m_nl` (% of `m`, KiB/blk `edges_nl`) | `18.42%` (`82.1 KiB`) | `23.56%` (`181.7 KiB`) |
| 256 KiB L2 fit: `edges` / `FlatQ` / `edges_nl` | `1/233` / `187/233` / `233/233` | `0/229` / `3/229` / `227/229` |
| 256 KiB 4-way L2 hit: `edges` / `nl_only` | `73.22%` / `93.75%` | `52.90%` / `93.68%` |
| `Psi_{S_nl}` dict (vs Open) | `4,191` words, `174.3 KiB` (`4.7x`/`5.5x`) | `7,745` words, `190.1 KiB` (`6.6x`/`7.6x`) |
| `S_bnl` maximal runs in `FlatQ` | `729.6/blk` (`28.79` r/run) | `1,122.9/blk` (`41.42` r/run) |
| Band-space `lit` `(D1∩tgt)` pieces (r/p) | `52.76` (`1.68` r/p; `21.6x` table) | `60.33` (`1.59` r/p; `21.5x` table) |
| Band-space zero-split + `D1`-contig (% of `m`) | `0.41%` (`1.54%` ignoring `D1`) | `0.38%` (`1.86%` ignoring `D1`) |

## Scoped obstruction (constructor-first verdict: STOP)

- **Band-space literal composition** shatters every literal `D2_word` band into `52.8` / `60.3` `(D1 ∩ target)` pieces (`1.68` / `1.59` r/p) because `59.2%` / `62.3%` of adjacent literal pairs break `D1`. Even `BOTH-D1` (`lit→lit`, len≥2) covers only `24.71%` / `19.13%` of `m` at `4.53` / `3.53` r/p (`1.45M` / `2.45M` new band ops).
- **Non-literal quotient $\Psi_{S_{\mathrm{nl}}}$** shrinks `edges` into 256 KiB L2 even on distinct blocks (`227/229` fit, `93.7%` hit vs `52.9%` for `edges`), and keeps `D2` structured (`3.70` / `3.26` r/p, `10.2%` descents), but pays a `4.7x` / `6.6x` dictionary explosion (`174–190 KiB/blk`, spills L1) and its constructor must still traverse all `S_lit` rows in row space (paying the same L2 miss rate as chasing them) since band-space composition shatters.
- **Direct `FlatQ` chase for `S_lit`** avoids wiring `S_lit` (`≤ 0.24` ns/row ceiling) but requires `F_S(k)` + `rank_{S_lit, F}(k)` + `rank_{S_bnl, L}` (or `band_of[k]`), totaling `~419 KiB/blk` on Wikidata (vs `445 KiB` `edges[0..m]`) with multiple dependent operations per hop.

**Reopen only if:** a coordinate escapes $\mathrm{id}_S : \pi_L \to \pi_F$'s `59–62%` `D1`-break rate, or a representation of $\Psi_{S_{\mathrm{nl}}}$ avoids both the `174–190 KiB/blk` dictionary and per-row `S_lit` tracing.

**Lean status:** `EqualWordMonotone.lean.txt` is an uncompiled draft specification (no Lean toolchain on this VM).
