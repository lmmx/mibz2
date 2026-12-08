# Derived-column runs are named by irreducible adjacent pairs (chain first-hit theorem)

**Kind:** structural theorem + exhaustive check + held-out census + scoped obstruction. Diagnostics
and mathematics only; nothing timed; no catalogue row.

**Frozen registration:** [`registration.md`](../../../research/permutation-product-probes/irreducible-chain-derived-runs/registration.md)
at `40af7ec08f4ae24b5450a37f6e567d0cc9d99c0c` (SHA-256 `df8c084e…115a`), base `origin/master`
`2ee4d802`. Record: [`INVESTIGATION.md`](../../../research/permutation-product-probes/irreducible-chain-derived-runs/INVESTIGATION.md);
manifest `data/SHA256SUMS`. Corpus `wikidata.bz2` SHA-256 `82f65ace…9915`, held-out = last 116 of
the 233 Open-admitted blocks (`104,398,845` B), admission code byte-identical to
`derived-column-rle-constructor`.

## Result

Let `Λ(i, i+1) = (LF i, LF i + 1)`, defined exactly when `L[i] = L[i+1]`. Its maximal paths
(*chains*) each end at one **irreducible pair**, an `L`-run boundary (a nonzero MTF index,
visible in the RLE2 stream before any `LF`). For any context interval `I = I(w)`:

> an inner pair `(i, i+1)` of `I` is a run boundary of the derived column `L_D` iff it is the first
> inner pair met by the `Λ^-1` (`FL`-direction) walk from its chain's terminal. Hence
> **`r_D(I) − 1 = #{L-run boundaries whose chain enters I's interior}`**, with no straddle or edge
> exception, `r_D ≤ r`, and hit offset `h ≤ LCP(τ) − |w|`.

Proof in the record (three lemmas: pair-`LF`, LCP growing by one along `Λ`, no straddles on inner
orbits). Checked exhaustively on every string `L` (all extended BWTs, so non-primitive and
multi-cycle included) over `{a,b}`, `n ≤ 14` and `{a,b,c}`, `n ≤ 9`, all `|w| ≤ 3`: 879,779
cases, 781,656 boundaries, 0 failures. On all 116 held-out blocks the chain hits equal the
directly computed boundaries row for row; `Σ r_D = 741,399`, reproducing the routing and
rle-constructor receipts.

This makes the band/run coincidence of `v4d` an invariant of `L` and `I`: any exact construction
of `L_D` must cut at these chain hits. The primary-row anchor adds only the
`[orig_ptr ∉ I] + Δ_split` terms already accounted for in
[`2026-12-06-derived-column-rle-constructor.md`](../constructors/2026-12-06-derived-column-rle-constructor.md).

## Census (held-out totals)

| quantity | value |
|---|---:|
| `L`-run boundaries selected (`r_D − 1` / irreducible pairs) | 741,283 / 7,508,577 = **9.87 %** |
| pair mass on selected chains | **90.3 %** of `n − 1` |
| mean chain length: selected / unselected | **127.2 / 1.5** |
| mean / max hit offset | 13.7 / 628 |

## Pricing a chain-seeded constructor (frozen rule `≤ 0.25 n`): STOP

| term | steps | `/ n` |
|---|---:|---:|
| walk every `L`-run boundary to first hit or chain end (`C_bnd`) | 21,069,647 | 0.202 |
| one backward word walk per `L_D` run (`C_word`) | 34,522,200 | 0.331 |
| total | 55,591,847 | **0.532** |
| reported only: fused (hit walk supplies the first `h+1` word letters) | 44,662,061 | 0.428 |

LCP foreknowledge would save 0.7 % (unselected chains already die after 1.5 steps). Word reading is
62 % of the total; `v4d` avoids it by sharing word suffixes.

## Locality obstruction (finite)

No rule reading `L` (equivalently RLE2/MTF symbols and letter counts) on a window of radius below
`n − 5` around `τ` decides selection in general. Verified families, `m = 1..200`: `abab bᵐ a`
vs `abab bᵐ⁺¹` (`w = aa`, `τ = 0`, one far letter changed) and `abb aᵐ ba` vs `bab aᵐ ba`
(`w = a`, `τ = n − 3`, adjacent transposition at distance `n − 4`, letter counts equal). Finite
counterexamples in that model, not a work lower bound.

## Disposition and next question

Theorem and census settled; row-level chain seeding STOP. Open, not taken: whether a cheap
*global* certificate in the RLE2 stream identifies the ~10 % of `L`-run boundaries with long
chains, which would leave a `Σ(h+1) ≈ 0.10 n` walk plus shared word spelling.
