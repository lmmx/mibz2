# Registration: derived-column runs named by irreducible adjacent pairs (chain first-hit)

Frozen on 6 December 2026 on `origin/master` `2ee4d802cc7db1878904780aa02bb32028abda52`, before
any implementation, census or exhaustive check. Investigation
`permutation-product-discovery--irreducible-chain-derived-runs`, mechanism
`irreducible-pair-chain-first-hit`.

Premises (read, not re-derived): the derived-BWT theorem as used by
[`derived-column-routing`](../derived-column-routing/registration.md) (first return of `LF` to a
context interval `I(w)` is `LF_D` of the derived column `L_D`; the emitted word is the derived
letter), and the derived-column-rle-constructor receipt
([`2026-12-06-derived-column-rle-constructor.md`](../../../frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md):
`r_D = 741,399` on the 116 held-out blocks; `bands(v4d) = r_D + [orig_ptr ∉ I] + Δ_split`). That
receipt's band/run census is not repeated here. Distinct from the live holds
`induction-band-correspondence` and `context-section-band-correspondence` (which explain why
`v4d`'s elimination produces the runs): this investigation names each run by an **upstream**
object, an `L`-run boundary, and prices acquiring `L_D` from that naming.

## Definitions

Cyclic bzip2 BWT column `L` of length `n`, `LF(i) = C[L[i]] + rank_{L[i]}(L, i)`, `FL = LF^-1`.
`I = I(w) = [lo, hi)` the rows whose rotation starts with `w` (here `w = top_3gram`, the
receipts' tie-break: longest interval, then smallest `lo`). Backward return on `I`:
`R(i) = LF^k(i)`, `k ≥ 1` least with `LF^k(i) ∈ I`; `β(i) = L[i] L[LF i] … L[LF^{k-1} i]`.
`L_D` on `I` assigns row `i` the derived letter determined by `β(i)`; `r_D(I)` counts its maximal
equal-letter runs. Pure cyclic: no primary-row anchor (that correction is the earlier receipt's).

- **Pair** `π = (i, i+1)`, `0 ≤ i < n−1`. **Λ** (pair LF): `Λ(i, i+1) = (LF i, LF i + 1)`,
  defined iff `L[i] = L[i+1]` (then `LF(i+1) = LF(i) + 1`). `Λ` is injective.
- **Irreducible pair:** `L[i] ≠ L[i+1]` (an `L`-run boundary; in bzip2 terms the position of a
  nonzero MTF index, visible from the RLE2 run structure before any `LF`).
- **Chain:** a maximal `Λ`-path. Every non-cyclic chain ends at exactly one irreducible pair (its
  terminal `τ`), so chains ↔ irreducible pairs (`r − 1` of them for `r` runs of `L`), plus
  `Λ`-cycles (periodic blocks only).
- **Marks:** *inner* pairs (`lo ≤ i`, `i + 1 < hi`) and *straddles* (`(lo−1, lo)`, `(hi−1, hi)`,
  when in range).

## Question and conjecture (frozen)

**Q1 (theorem).** For every cyclic BWT and every context interval `I(w)`:
an inner pair `π` is a run boundary of `L_D` iff, following `Λ` from `π` (step 0 checks `π`
itself for irreducibility), an irreducible pair or a straddle is met before a later inner pair.
Consequently, splitting each chain at its straddles into segments,

`r_D(I) − 1 = Σ_segments [segment contains an inner pair]`,

i.e. each `L_D` run after the first is named by the chain terminal (an `L`-run boundary) whose
forward (`Λ^-1`, `FL`-direction) pair orbit first enters `I`'s interior there, with at most two
straddle exceptions; hence `r_D(I) ≤ (r − 1) + 3` and the hit offset satisfies
`h ≤ LCP(τ) − |w|`. Prove it; then check it **exhaustively** (every primitive and non-primitive
cyclic text over `{a,b}` for `n ≤ 14` and over `{a,b,c}` for `n ≤ 9`, every `w` with `1 ≤ |w| ≤ 3`
that occurs) and on every held-out block by computing `L_D` directly (one `LF` walk) and comparing
per block. On the held-out blocks `Σ r_D` must reproduce `741,399`; a different total is reported
as a pin or definition discrepancy before anything else.

**Q2 (selection, census only).** Per held-out block: `r`, chains, chains whose forward orbit meets
an inner pair (`hits`), hit offsets `h`, chain lengths, irreducible-LCP mass, and the fraction of
`L`-run boundaries selected.

**Q3 (pricing a chain-seeded constructor, counts only).** Row-level step counts, charged in full:

- `C_bnd = Σ_τ min(len(τ), h(τ) + 1)`: forward `FL` steps from every `L`-run boundary, each with an
  adjacency test, until the first inner hit or the chain ends (no foreknowledge of which chains
  hit; non-hitting chains are walked to their end).
- `C_word = Σ_{L_D runs} |word|`: one representative backward walk per run to read its letter.
- Compare `C_bnd + C_word` with `n` (one full walk) and with `v4d`'s `11,996,922` elimination
  steps (interval steps, receipt figure).

**Decision rule.** The chain-seeded construction is *promising* (worth a later, separately
registered constructor) only if `C_bnd + C_word ≤ 0.25 n` summed over the held-out set, since each
chain step costs at least one dependent random load plus an adjacency test, against Open's
vectorised full walk. Otherwise it is a scoped STOP for row-level chain seeding, and the measured
mass (where it is spent: non-hitting chains, long hit offsets or word reading) is the finding.

**Q4 (locality obstruction, finite).** Search small texts for pairs of BWTs with identical `L`
on a window of radius `K` around an irreducible pair `τ` (same run letters and lengths there, hence
the same MTF/RLE2 data locally up to the move-to-front state) whose `τ` differs in hit status, for
the largest `K` the search reaches. Report as a finite counterexample, not a lower bound, with the
model stated.

## Budget and outputs

Four active hours, this session's container only; no timing, no workstation queue, no spending,
no launch. Standalone `#![forbid(unsafe_code)]` crate here (public `mibz2` API only), a Python
exhaustive checker, append-only `INVESTIGATION.md`, raw per-block TSV with SHA-256, receipt
`frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md`, delta. Corpus as in the
premises: `wikidata.bz2` rebuilt from `origin/bench-data` via `bench/wikidata.py`, SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; held-out = last 116 of the
233 Open-admitted primary blocks (admission as in `derived-column-rle-constructor`; if admission
cannot be reproduced locally, the last 116 blocks with `I(top_3gram)` density as the receipts'
`m·200 ≥ n`, and the deviation reported).
