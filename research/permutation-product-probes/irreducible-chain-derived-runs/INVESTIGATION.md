# Investigation: derived-column runs named by irreducible adjacent pairs

Append-only record for `permutation-product-discovery--irreducible-chain-derived-runs` (mechanism
`irreducible-pair-chain-first-hit`). Registration frozen at
`40af7ec08f4ae24b5450a37f6e567d0cc9d99c0c` ([`registration.md`](registration.md), SHA-256
`df8c084e62e5fa59c92792df76efae849e506899ebb84fe283282f8d2164115a`) before any implementation,
check or census.

## Pins

- Base: `origin/master` `2ee4d802cc7db1878904780aa02bb32028abda52`.
- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` (`bench/wikidata.py build`, 431 blocks, 0
  windows failed), SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
  Admission copied verbatim (`src/open_core.rs` is byte-identical to
  `derived-column-rle-constructor/src/open_core.rs`): 233 admitted, held-out = last 116,
  `104,398,845` B.
- Machine: this session's 4-vCPU container, `rustc 1.99.1`. Counts only; nothing is timed.
- Code: `check_chains.py` (exhaustive), `locality_search.py` (Q4), `src/main.rs` (census),
  `#![forbid(unsafe_code)]`, `cargo fmt` and `cargo clippy --release -- -D warnings` clean.
  SHA-256 of sources and outputs in `data/SHA256SUMS`.

## Q1: theorem and proof

Notation as in the registration: `Λ(i, i+1) = (LF i, LF i + 1)`, defined iff `L[i] = L[i+1]`;
`I = I(w) = [lo, hi)`; inner pairs lie inside `I`; `β(i)` is the backward return word.

**Lemma 1 (pair LF).** `LF(i) + 1 = LF(i+1)` iff `L[i] = L[i+1]`. If `L[i] = L[i+1] = c` the two are
consecutive `c`-occurrences, so their ranks differ by one. If `L[i] ≠ L[i+1]`, `LF(i) + 1` is either
past the end of `c`'s bucket or the `LF` of the next `c` after `i`, which is not `i + 1`. So `Λ` is
defined exactly off the irreducible pairs, and injective because `LF` is.

**Lemma 2 (LCP grows along Λ).** The rotation of `LF(x)` is `L[x]` followed by the rotation of `x`.
When `Λ(π)` is defined both rows gain the same first letter, so `LCP(Λπ) = LCP(π) + 1` (with
`∞ + 1 = ∞` for equal rotations of a non-primitive block). Along `Λ^-1` the LCP falls by one per step.

**Lemma 3 (no straddles on inner orbits).** If `π` is inner then `LCP(Λ^j π) ≥ |w| + j`. A pair
with `LCP ≥ |w|` has both rows starting with `w` or neither, so `Λ^j π` (`j ≥ 1`) is inner or
outside `I`, never a straddle (a straddle has `LCP < |w|`).

**Theorem.** For an inner pair `π = (i, i+1)`, `β(i) = β(i+1)` iff, following `Λ` from `π`, an
inner pair is reached (at some step `k ≥ 1`) before any irreducible pair (step 0 included).

*Proof.* (⇐) For `0 ≤ j < k`, `Λ^j π = (LF^j i, LF^j i + 1)` is defined and reducible, so by
Lemma 1 `LF^j(i+1) = LF^j(i) + 1` and `L[LF^j i] = L[LF^j(i+1)]`. For `1 ≤ j < k`, neither row is in
`I` (Lemma 3: both or neither, and both would make `Λ^j π` inner). At `k` both rows are in `I`. So
both walks return at step `k` having read the same letters. (⇒) If `β(i) = β(i+1)` with common
length `k`, induction on `j < k`: the rows `LF^j i` and `LF^j(i) + 1 = LF^j(i+1)` carry equal letters,
so `Λ^{j+1} π` is defined, and `Λ^k π` has both rows in `I`. ∎

**Chain form.** `Λ` is a partial injection on the `n − 1` pairs with no image exactly at
irreducible pairs, so its components are paths, each ending at one irreducible pair `τ`, and cycles
(only where `LCP = ∞`, by Lemma 2). By the theorem an inner pair is a run boundary of `L_D` iff it is
the last inner pair on its path before `τ`, i.e. the **first inner pair met by the `Λ^-1` walk from
`τ`** (`FL` direction, `τ` itself included); inner pairs on cycles are never boundaries. Hence

`r_D(I) − 1 = #{L-run boundaries τ whose Λ^-1 chain meets I's interior}`,

with **no straddle or other exception** (Lemma 3 removes the two straddle terms the registration
allowed for). Corollaries: `r_D(I) ≤ r` (runs of `L`); the hit offset satisfies
`h ≤ LCP(τ) − |w|`; chain length `≤ LCP(τ) + 1`, so `Σ_τ (LCP(τ) + 1) ≥ n − 1` on primitive
blocks.

**Exhaustive check** (`check_chains.py 14 9`, 10.2 s): every string `L` (each is an extended BWT,
so non-primitive and multi-cycle blocks are included) over `{a,b}` with `n ≤ 14` and over
`{a,b,c}` with `n ≤ 9`, every occurring `w` with `1 ≤ |w| ≤ 3`; `I(w)` asserted to be an interval;
direct `L_D` boundaries equal to the per-pair characterisation and to the seeded `Λ^-1` walk (no
duplicates), the bound and `h ≤ LCP − |w|`:

| alphabet | strings | cases `(L, w)` | boundaries | boundaries from straddle seeds |
|---|---:|---:|---:|---:|
| `{a,b}`, `n ≤ 14` | 32,766 | 413,198 | 576,408 | 0 |
| `{a,b,c}`, `n ≤ 9` | 29,523 | 466,581 | 205,248 | 0 |

The zero straddle column was what led to Lemma 3; it is stated as found, after the frozen run.

**Held-out blocks** (`census`, 15 s, `data/census_heldout.tsv`): on all 116 blocks the set of
first inner hits equals the directly computed boundary set row for row and `r_D = hits + 1`.
`Σ r_D = 741,399`, reproducing the routing and rle-constructor receipts; `Σ|I| + 111 = 2,832,044`
anchors, matching `v4d`'s anchor visits. All blocks are single-cycle; no `Λ`-cycles; `h > LCP − 3`
never occurs.

## Q2: selection census (held-out totals)

| quantity | value |
|---|---:|
| `L`-runs `r` / irreducible pairs | 7,508,693 / 7,508,577 |
| chains hitting `I` (`= r_D − 1` summed) | 741,283 (**9.87 %** of `L`-run boundaries; per block 5.1–14.0 %, median 10.2 %) |
| pair mass on all chains (`= n − 1` per block) | 104,398,729 |
| pair mass on hitting chains | 94,258,868 (**90.3 %**) |
| mean chain length: all / hitting / non-hitting | 13.90 / **127.16** / **1.50** |
| hit offset `h`: mean / max | 13.74 / 628 |
| irreducible LCP sum (all / hitting) | 211,076,148 (`2.02 n`) / 126,715,542 |

The chain population is sharply bimodal: one `L`-run boundary in ten carries a long chain that
reaches the trigram section, and these chains hold nine tenths of all adjacent-pair mass; the rest
die after one or two steps.

## Q3: pricing chain-seeded acquisition (counts, frozen rule)

| term | steps | `/ n` |
|---|---:|---:|
| `C_bnd` (walk every `L`-run boundary until first hit or chain end) | 21,069,647 | 0.2018 |
| of which hit offsets `Σ (h+1)` | 10,929,786 | 0.1047 |
| of which non-hitting chains, walked to their end | 10,139,861 | 0.0971 |
| `C_word` (one backward walk per `L_D` run) | 34,522,200 | 0.3307 |
| **`C_bnd + C_word`** | **55,591,847** | **0.5325** |

Per block `(C_bnd + C_word)/n` is 0.397–0.928 (median 0.489). Against `v4d`'s 11,996,922
elimination steps (interval steps), `C_bnd` alone is 1.76× and the total 4.63× as many (row) steps.

**Verdict (frozen rule: promising only if `≤ 0.25 n`): STOP** for row-level chain seeding.

Reported, not gated:

- *Fused walk.* The first `h + 1` letters of the word of the run a hit opens are exactly the letters
  read by that hit's `Λ^-1` walk (rows `FL^j(t) + 1`, `j = h..0`, none in `I` by Lemma 3), so a
  constructor that keeps them saves `Σ (h+1)`: `44,662,061` steps, `0.428 n`, still above the rule.
- *LCP oracle.* Stopping non-hitting chains once their LCP drops below `|w|` (which needs `LCP(τ)`,
  not available upstream) gives `C_bnd = 20,912,864` (−0.7 %): non-hitting chains already die
  almost at once, so foreknowledge of LCP buys nothing.
- Where the mass is: word reading (62 % of the total) dominates. Any acquisition that spells each
  run's word separately pays it; `v4d` avoids it by sharing word suffixes in its rule DAG.

## Q4: locality (finite counterexamples)

`locality_search.py`: over all binary `L` with `n ≤ 12` and `|w| ≤ 2`, the largest window radius
`K` around an irreducible pair `t` on which two strings agree while `t`'s hit status differs is
`K = n − 3` (`data/locality_search.txt`) and, with letter counts also equal (same `C` array and `F`
column), `K = n − 5` (`data/locality_search_same_counts.txt`). Both witnesses extend to parametric
families, checked for `m = 1..200` (`data/locality_family.txt`):

- `abab bᵐ a` (hit) vs `abab bᵐ⁺¹` (no hit), `w = aa`, `t = 0`: one letter at the far end of the
  block flips the hit.
- `abb aᵐ ba` (hit) vs `bab aᵐ ba` (no hit), `w = a`, `t = n − 3`: an adjacent transposition at
  distance `n − 4` from `t`, letter counts unchanged, flips the hit.

Scope: these are finite, verified families in the model "a rule that reads `L` (equivalently the
RLE2/MTF symbols and the letter counts) on a window around `τ`". They show no such rule of radius
below `n − 5` decides hits in general. They are not a lower bound on a sequential algorithm's work.

## What this settles and the next question

- **Settled (proof + exhaustive + 116/116 blocks):** each run of the derived column after the first
  is named by exactly one `L`-run boundary: the one whose `Λ^-1` chain enters the section's interior
  first at that run's start. Upstream, `L`-run boundaries are the nonzero MTF positions, visible in
  the RLE2 stream before any `LF`; `r_D − 1` of them (9.87 %) are selected, with no straddle or edge
  exception; the primary-row anchor of `A` adds only the `[orig_ptr ∉ I] + Δ_split` terms already
  accounted for by `derived-column-rle-constructor`. The band/run coincidence is therefore an invariant of `L` and `I`: any exact
  construction of `L_D`, elimination or otherwise, must cut at exactly these chain hits.
- **Scoped STOP:** seeding a row-level walk at every `L`-run boundary costs `0.53 n` (`0.43 n` fused),
  above the frozen `0.25 n`; selection is not locally decidable from the window around `τ`.
- **Next distinct question (not taken here):** the hitting chains are long (mean 127) and hold 90 % of
  pair mass while moving in lockstep with their partner row. A construction that follows only the
  ~10 % of boundaries whose chain is long, if they can be identified by a cheap *global* (not local)
  certificate such as a run-length or LCP-class property of the RLE2 stream, would pay
  `Σ(h+1) ≈ 0.10 n` plus shared word spelling. Whether such a certificate exists is open; Q4 rules
  out only window-local ones.
