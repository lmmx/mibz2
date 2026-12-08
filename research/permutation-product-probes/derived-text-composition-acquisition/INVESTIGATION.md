# Acquisition by composition along the context tree

Append-only record of `permutation-product-discovery--derived-text-composition-acquisition`
(mechanism `derived-text-composition-build`; derived-BWT campaign lead 4). Registration frozen
at `4b40757e` ([`registration.md`](registration.md), SHA-256 `b7fc8e3e…6e68`) before any data.

## 1. Setup (6 December 2026)

- Crate: `#![forbid(unsafe_code)]`, public `mibz2` API only; `cargo fmt` and
  `cargo clippy --all-targets --release -- -D warnings` clean; `rustc 1.99.1`. The admission,
  `E_sub`, `E_hop` and self-loop code is the depth-one probe's, with one change: each band carries
  the emitted word as a 61-bit polynomial hash over `GF(2^61 − 1)` (a monoid under
  concatenation; a self-loop piece that traverses band `x` `q` times emits `x^q`).
- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` windows with `bench/wikidata.py build`
  (needs `lbzip2` on `PATH`), SHA-256 `82f65ace…9915`; 431 blocks, 233 Open-admitted, held-out
  = admitted blocks 117–232.
- Command: `derived-text-composition-acquisition run wikidata.bz2 data/heldout_levels.tsv
  --threads 4`, then `python3 summarise.py > data/summary.txt`. About one minute on 4 vCPU.
- Checks on every block, depth, strategy, policy and method: final bands reproduce the direct
  `LF` walk row for row (destination and word hash; destinations only under `route`); every band
  of a valid policy, at every level, lies inside one `L`-run; under `E_sub` with a valid policy,
  steps ≥ eliminated bands ≥ `F(T)` (§3). All passed.

## 2. Results against the frozen rules

E0 reproduced exactly: `Σ n = 104,398,845`, `Σ r(L) = 7,508,693`, `Σ k(u_3) = 2,831,933`,
`Σ r_D(u_3) = 741,399` (the last from the word-labelled final bands after maximal equal-word
merging, so the word hashes are checked against an independent count as well). The probe also
reproduces the depth-one receipt's Q5 independently: `letter`/`route`/`E_sub` = `12,625,710`
against direct `13,335,868` = `0.9467×`.

Sums over 116 blocks; `best` takes the cheaper of `E_sub` and `E_hop` per level.

| depth `d` | `Σ k` | direct `E_sub` | best valid chain | ratio | blocks below direct | first level via `u[0]` |
|---:|---:|---:|---|---:|---:|---:|
| 3 | 2,831,933 | 13,335,868 (`0.1277 n`) | `chain`/`word`/`best` 12,501,096 | **0.9374×** | 116/116 | 0.7831× |
| 4 | 1,908,569 | 14,365,016 | `letter`/`raw`/`E_sub` 14,283,117 | 0.9943× | 112/116 | 0.9122× |
| 6 | 1,352,540 | 15,103,292 | `letter`/`word`/`best` 15,104,609 | 1.0001× | 38/116 | 0.9408× |
| 8 | 621,237 | 15,574,339 | `chain`/`word`/`best` 15,257,773 | 0.9797× | 31/116 | 0.8173× |

- **D1 (≤ 0.50× at `d = 3`): STOP.** The best word-valid composition is `0.9374×` direct.
  Routing-only merging, which a derived column cannot use, reaches `0.9285×`.
  `E_hop` is worse than `E_sub` at every first level (`1.49–3.26×` direct), so `best`
  takes `E_hop` only at deeper levels.
- **D2 (each level cheaper than the last, ≥ 90% of blocks at every depth): fails.** Strictly
  decreasing per-level steps in 116/116 blocks at `d = 3`, 44/116 at `d = 4`, 106/116 at
  `d = 6`, 11/116 at `d = 8`. In aggregate the first descent is steep (`d = 3`: level totals
  `10,443,926 → 1,677,083 → 380,087`), but the first level is 78–94% of every chain.
  Deeper levels are not monotone: a long single-path extension can cost more than its parent
  where the section stays wide and the bands split.
- **D3 (`d ∈ {4, 6, 8}` at ≤ 0.50×): no opportunity.** Composition saves at most 2% beyond the
  trigram.
- **Word-labelled merging between levels is a no-op.** Bands entering level 2 are identical
  under `raw` and `word` (`d = 3` letter: `925,000 = r(L_C)`, the depth-one receipt's count). This
  is expected from the induction-band correspondence: endpoint induction onto one section
  already outputs the derived column's maximal equal-word runs. Only routing merging shrinks
  them, by 3–8%.

## 3. Why: a floor for every word-valid chain

**Proposition.** Start band elimination from `L`'s run bands and allow any sequence of
nested or non-nested intermediate sections, any elimination order within a level and any
merge of adjacent bands that emit the same word. Then the total number of `E_sub`
substitutions needed to reach a target section `T` is at least `F(T)`, the number of maximal
pieces of `L`-runs lying outside `T`.

*Proof.* A band is a contiguous set of rows emitting one word; the first letter of the word
emitted from row `i` is `L[i]`, so `L` is constant on the band's rows, which therefore lie in a
single `L`-run. Splitting keeps this true and equal-word merging preserves it. Bands are split
at section boundaries before elimination, so a band removed at any level lies inside one piece
of an `L`-run outside `T`, and every row outside `T` is removed with some band. So at least
`F(T)` bands are eliminated. In a single-cycle block, eliminating a band whose rows are not fixed
points costs at least one substitution, since the current first-return map is a bijection on the
remaining rows and some band points into the eliminated one. ∎

Checked as an assertion on every valid `E_sub` run (§1). On held-out Wikidata:

| `d` | `F(T)` | `/ n` | `/ r(L)` | `F / direct E_sub` | best valid chain / `F` |
|---:|---:|---:|---:|---:|---:|
| 3 | 7,462,224 | 0.0715 | 0.9938 | **0.5596** | 1.675 |
| 4 | 7,497,637 | 0.0718 | 0.9985 | 0.5219 | 1.905 |
| 6 | 7,507,307 | 0.0719 | 0.9998 | 0.4971 | 2.012 |
| 8 | 7,505,007 | 0.0719 | 0.9995 | 0.4819 | 2.033 |

For the trigram consumer, D1's bar (`0.50×` direct) lies below the floor (`0.5596×`) of every
word-valid composition, so the STOP holds for chains and orders not tried here too. `v4d`'s
recorded elimination (`11,996,922` steps, its own endpoint count) is already `1.608 F`. A band-elimination constructor
that starts from `L`'s runs therefore cannot cut its elimination work by more than about 38%
from `v4d`, under any ordering or any composition tree. Given `v4e`'s ~2.5× four-lane Open with
elimination about 70% of construction (constructor receipt; VM, VOID cells), that headroom
cannot reach parity. This is an inference from recorded ratios, not a measurement.

Escapes the proposition leaves open, each a different mechanism:

1. **Bands that span `L`-runs.** Only routing-only merging produces them, and it reached only
   `0.9285×`, with the words still to recover.
2. **Not starting from `L`'s runs.** For example, obtain the first-level section's runs from
   upstream decoder structure, the MTF/RLE2 stream or the Huffman stage. That is §3's question
   in the composition note, and the constructor receipt's conclusion.
3. **Multi-context consumers.** They pay the first level once. The floor applies once to the
   union of the targets, which is the depth-one receipt's `K* = 2` amortisation, not a
   single-column win.

## 4. Disposition

STOP for composition-order band elimination of a single derived column from `L`
(trigram consumer), with the floor proposition as the structural reason. Deeper contexts give
no conditional opportunity. Budget used: about 1.5 of 3 active hours; no timings, no spend.

## 5. Reconciliation with a concurrent investigation (6 December 2026)

While this PR was in CI, an independent lead-4 investigation merged:
`permutation-product-discovery--derived-acquisition-by-composition`
([receipt](../../../frontier/atlas/products/2026-12-06-derived-acquisition-by-composition.md), #2586).
It used the same engine and corpus with a separately frozen registration and a different
question: the depth-8 path and a 16-target 4-gram trie. Its admission was not blocked because its
mechanism id equals this investigation's slug, not its mechanism.

- **Cross-reproduction.** Where the two coincide, the totals are identical: depth-8 direct
  `E_sub` `15,574,339`, full chain `E_sub` `15,290,168` (`0.9818×`), chain `E_hop` `24,548,508`.
  The first-level share matches (83.2%). This confirms both engines' exactness on the shared cells.
- **What this record adds:** the trigram-consumer verdict (`0.9374×`, D1 STOP) and depths 3, 4
  and 6; the bigram intermediate; word-labelled intermediate merging (a no-op); and the floor
  proposition (§3). The proposition turns #2586's empirical mechanism, "1.7–2.1 steps per `L`
  run whatever the depth", into a lower bound: at least one substitution per `L`-run piece
  outside the target, for every word-valid chain and order.
- **Bearing on #2586's next question** (a target-driven union root `A_U` eliminated once, then
  split). That route still starts from `L`'s runs, so for targets `T_1, …, T_K` its total
  `E_sub` is at least `F(T_1 ∪ … ∪ T_K)`, about `r(L)` minus the `L`-runs inside the targets.
  A union root can only share the work above that floor; it cannot go beneath `≈ r(L)`
  eliminations.
