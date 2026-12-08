# Square tails, local periods and correlation in Open's once-used residual

- **Investigation:** `grothendieckian-synthesis--residual-square-tails`
- **Mechanism:** `residual-square-tail-census`
- **Protocol frozen** on 8 December 2026 at base `origin/master` `3de546749bef154bbb56db392b6a5ca5109b2c23`, before any checker code or corpus measurement.

## Frozen pre-data protocol

### 1. Question

On the 116 held-out Wikidata blocks, shipped `OpenCells` (`tau = 16`) takes 13,525,480 visits. 8,485,986 of them (62.7%) start inside the once-used residual `U_1` (17,720,930 bytes, 17.0%), at 2.09 bytes per visit (`research/synthesis/open-residual-run-floor/README.md`). That record bounds methods that read `L` through its runs. It says nothing about **periodicity in the text itself**, which word combinatorics treats through squares, local periods and autocorrelation, and which need not appear as long `L`-runs.

This investigation settles one question: **how much of `U_1` can any periodicity-generating operation produce without an Open visit?** A periodicity-generating operation emits a byte `x[j]` as `x[j - p]` because `j` continues a repetition of period `p` that is already present. The investigation measures:

1. **Square-tail census.** For a period bound `Q` in {1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 64, 128, 256} and an order `rho` in {>1, 1.5, 2, 3}, let `T(Q, rho)` be the set of positions `j` that lie in the tail (beyond the first period) of a repetition of period `p <= Q` and order at least `rho`. The census reports the share of `U_1` bytes in `T(Q, rho)`, by syntactic class, and the number `S(Q, rho)` of `U_1` visits whose whole emitted word lies in `T(Q, rho)`.
2. **Local periods at visit cuts.** The central local period `pi(x, k)` (order 2, word-algebra `central-local-period`) at every `U_1` visit cut, capped at 64.
3. **Correlation.** The lag-`p` autocorrelation (match rate `x[j] = x[j - p]`) of GUID hex digits within one GUID, `p = 1..32`, against the uniform i.i.d. hex model, whose exact value is 1/16 at every lag. Also the bordered-word rate and `p(w)/|w|` of the maximal `U_1` segments.

Every census figure is reported against a **shuffled null**. In each block the bytes at `U_1` positions are permuted among themselves with a fixed seed. Non-`U_1` bytes and the visit cuts stay fixed. The null keeps the unigram distribution and removes sequential structure. The difference between real and null is the periodicity that is not explained by letter frequencies.

### 2. Material drawn on (paths and pins)

mibz2 at `3de546749bef154bbb56db392b6a5ca5109b2c23`:
- `research/synthesis/open-residual-run-floor/README.md` and `checker/src/main.rs`. The block loader, BWT column, induced system `S_16` and `len_fl`, `U_1` mask (`top_3gram` one-use return words) and syntactic classifier are reused unchanged. Parity with its held-out figures is check E1.
- `research/composition-probes/residual-visit-contraction/RESULTS.md`: 50.6% of Open visits on ASCII digits; residual bands average 1.80 rows.
- `frontier/claims/grothendieckian-synthesis.toml` (the GUID ground statement: "not a bound on the decoder").

spin-arb/word-algebra at `3dfaabc`:
- `library/constructions/critical-factorisation/local-period.md` (`central-local-period`: order-`rho` central local period, window criterion).
- `library/constructions/critical-factorisation/critical-factorisation-theorem.md` (`critical-factorisation-theorem`).
- `library/constructions/appcw8-local-periods.md` (internal and external minimal squares; `MLP_w(i) <= p(w)`).
- `library/structures/period-set/period-set.md` (periods and borders; Guibas–Odlyzko).
- `library/constructions/appcw6-clumps-and-principal-periods.md` (autocorrelation and clumps).
- `library/laws/fine-wilf.md`.

### 3. Form of result sought

Type **(b) or (c)**: an exact census with a proved upper bound on the visits that any periodicity-generating operation can remove from `U_1`. The result is either a bridge with a paper estimate against Open's visits, or a precise obstruction with its witness. There is no wall timing, no new constructor and no `src/` or `bench/` edit.

### 4. Checks

- **E0 (exhaustive and seeded synthetic checks, 0 mismatches required):**
  - The linear-time tail computation (maximal match runs of `x[j] = x[j - p]` with length at least `ceil((rho - 1) p)`) equals the brute-force definition. That definition says a repetition `x[k..e)` has period `p`, `(e - k) / p >= rho`, and `j` lies in `[k + p, e)`. Checked on all binary words with `n <= 12`, all ternary words with `n <= 8`, and 2,000 seeded random words with `n <= 64` over alphabets of 2 to 16 letters.
  - `pi(x, k)` from the window criterion equals the brute-force least central square (root suffix-comparable on the left and prefix-comparable on the right) on the same words. It is `<= p(x)`, and some cut attains `p(x)` (critical factorisation theorem) on every word checked.
  - The unbordered-word count recurrence `u(2m) = q u(2m - 1) - u(m)`, `u(2m + 1) = q u(2m)` equals enumeration for `q = 2` with `n <= 14` and `q = 3` with `n <= 9`.
  - The closed-form i.i.d. tail density (Section 5) agrees with 2^24-symbol uniform simulations to within 4 standard errors, for `q in {2, 4, 16}` and `p <= 8`.
- **E1 (parity):** the pinned `wikidata.bz2` (SHA-256 `82f65ace…c29915`) has 233 Open-admitted blocks, 117 train and 116 held-out. Held-out must reproduce `U_1` = 17,720,930 bytes, total Open visits 13,525,480 and `U_1` visits 8,485,986 exactly. Every block's visit words must partition the text (`sum len_fl = n`).
- **E2 (census):** held-out is the frozen verdict split. Train is reported alongside.

### 5. Proposition to be proved (stated before data)

**Proposition A (the cap).** Fix a kept set `K` (visit starts) and a generator that may emit, with free oracle knowledge of where repetitions start and end, every byte in `T(Q, rho)`. A visit can then be removed only if every byte of its emitted word lies in `T(Q, rho)`. Hence the number of `U_1` visits removed is at most `S(Q, rho)`, and `U_1` bytes per visit is at most `|U_1| / (V_U1 - S(Q, rho))`.

**Proposition B (i.i.d. tail density).** For i.i.d. uniform letters over `q` symbols, the match indicators `x[j] = x[j - p]` (for fixed `p`) are i.i.d. Bernoulli(`theta = 1/q`). Then `P(j in T_p(rho = 2)) = theta (1 - sum_{s=0}^{p-2} (s + 1)(1 - theta)^2 theta^s)`.

### 6. Frozen decision rule (held-out `U_1`, `rho = 2`, `Q = 256`)

Let `f = S(256, 2) / V_U1` and `f0` be the same figure under the shuffled null.
- **OBSTRUCTION** if `f < 5%`. No periodicity-generating operation can raise `U_1` bytes per visit by more than a factor `1 / (1 - f)`. The record states this as the obstruction, and no idea claim is opened.
- **BRIDGE** if `f >= 15%` and `f - f0 >= 10` percentage points. A paper estimate against Open's visits is written, and an idea claim for a bounded probe is opened in `decoder-composition`.
- **SCOPED** otherwise. The census is recorded with the classes that carry the tail, and there is no claim.
- **GUID correlation:** `AT_IID` if every lag `1..32` has a hex match rate within 0.004 of 1/16 (excluding lags that hit the fixed version or variant nibbles, which are reported separately). Otherwise the lags that deviate are reported as structure.

### 7. Budget

One working session on one cloud host, at most three hours of wall time for checker and census together. The corpus is the Wikidata corpus only. Dense corpora are out of scope, and the run-floor record already covers them.

---

## Results (after the freeze; protocol commit `75258c9891`)

Checker: `checker/` (`#![forbid(unsafe_code)]`, `cargo run --release -- selftest`, then `census corpora/wikidata.bz2 data`). Raw tables and environment are in `data/` and checked by `data/SHA256SUMS`. The census took 41.9 s on 4 vCPUs.

### E0 and E1

- **E0 passed with 0 mismatches.** It covered 20,030 words: all binary words with `n <= 12`, all ternary words with `n <= 8`, and 2,000 seeded random words.
  - The tail arrays match the brute-force repetition definition for all four orders.
  - At 209,149 cuts, `pi(x, k)` from the window criterion equals the explicitly constructed least central square.
  - On all 19,990 words with `n >= 2`, `max_k pi(x, k) = p(x)` (critical factorisation theorem).
  - The unbordered recurrence matches enumeration in 23 cells.
  - Proposition B is within 4 SE of a 2^24-symbol simulation in 24 cells (`q in {2, 4, 16}`, `p <= 8`).
- **E1 parity is exact.** Held-out gives `U_1` = 17,720,930 B, 13,525,480 Open visits and 8,485,986 `U_1` visits. In all 233 blocks, the `len_fl` words of `S_16` partition the text contiguously from `orig_ptr`. Every block also re-passes the run-floor record's Theorems 1, 2A and 2B.

### Proofs

**Lemma (tails are match runs).** Fix `p` and let `m_p[j] = [x[j] = x[j - p]]` for `j >= p`. A factor `x[k..e)` has period `p` exactly when `m_p` is 1 on `[k + p, e)`. Every factor with period `p` therefore lies in a maximal one, `x[a - p..b)`, where `[a, b)` is a maximal run of ones of `m_p`. Its tail `[k + p, e)` is contained in `[a, b)`, and the maximal factor has the largest order. So `j` is in `T_p(rho)` exactly when `j` lies in a maximal run `[a, b)` with `(b - a) + p >= rho p`, that is `b - a >= (rho - 1) p`. This computes `T(Q, rho)` in `O(nQ)`; E0 checks it.

**Proposition A (the cap).** Open's visits partition the text into the words `x[k_i..k_{i+1})` (checked in E1). Suppose a visit is removed while some byte `x[j]` of its word lies outside `T(Q, rho)`. Then `x[j]` is produced neither by the walk, since its visit is gone, nor by the generator, which by definition emits only bytes in `T(Q, rho)`. Granting the generator free knowledge of every repetition's start, period and end only enlarges what it can emit. So the visits removed form a subset of the `S(Q, rho)` visits whose whole word lies in `T(Q, rho)`. The bound needs no assumption about how the generator learns `p`, so it also covers any kept set that re-cuts the walk around generated stretches: re-cutting cannot make a byte outside `T` free.

**Proposition B (i.i.d. density).** For i.i.d. uniform letters, `m_p[j]` depends on `x[j]` and `x[j - p]`. Given all earlier letters, `x[j]` is fresh and uniform, so `m_p[j]` is Bernoulli(`1/q`) independently of `m_p[j']` for `j' < j`. The run of ones through `j` has left and right extents `A` and `B`, each geometric with `P(A >= a) = theta^a`. Then `j` is in `T_p(2)` iff `m_p[j] = 1` and `A + B + 1 >= p`, and `P(A + B = s) = (s + 1)(1 - theta)^2 theta^s`. E0 checks the formula. Proposition B applies to GUID digits because the correlation test below finds them i.i.d.

### Frozen verdict: OBSTRUCTION (held-out `U_1`, `rho = 2`, `Q = 256`)

| | real | shuffled null |
|---|---:|---:|
| `U_1` bytes in square tails `T(256, 2)` | 4.12% | 3.58% |
| `U_1` visits wholly in square tails, `S(256, 2)` | **412,236 / 8,485,986 = 4.858%** | 269,673 = 3.178% |
| Cap on `U_1` bytes per visit (Prop. A) | 2.088 → **≤ 2.195** | 2.157 |
| All Open visits wholly in square tails | 641,302 / 13,525,480 = 4.74% | 3.69% |

`f = 4.858% < 5%`, so **OBSTRUCTION**. Train gives 4.985% (null 3.237%). Both splits sit just under the 5% bar, and the verdict is close to the knife edge.

The obstruction: no periodicity-generating operation, with any period up to 256 and free oracle knowledge of every repetition's extent, can remove more than 4.86% of Open's `U_1` visits. Equivalently, it cannot raise `U_1` bytes per visit by more than 5.1%. Of that share, only 1.68 percentage points exceed what the residual's own letter frequencies produce by chance. Across the whole held-out decode the cap is 641,302 visits, and bytes per visit could move at most from 7.72 to 8.10 before any cost is paid.

Where the squares are:
- The cap is almost entirely period 1. `S(1, 2)` = 361,245 visits, and periods 2 to 256 add only 50,991.
- Cubes (`rho = 3`) give only 41,029 visits, 0.48%.
- By class at `Q = 256`, the share of each class's `U_1` visits wholly in square tails is:

| class | real | null |
|---|---:|---:|
| GUID | 5.25% | 3.57% |
| entity IDs | 9.35% | 3.57% |
| numeric/time | 8.31% | 3.44% |
| UTF-8 | 6.23% | 2.16% |
| ASCII text | 3.79% | 3.35% |
| JSON punctuation | 0.28% | 0.94% |

The structural reason, from the critical factorisation theorem: a removable visit needs its whole word inside a square tail. The local-period census at the 8,485,986 `U_1` visit cuts shows that **95.32% have no central square of period ≤ 64** (null 96.54%). `pi = 1` holds at 4.32% (null 3.36%), `pi = 2` at 0.27%, and every `pi >= 3` together at 0.09%. By `MLP_w(i) <= p(w)` and the theorem's window form, a cut with `pi > 64` lies in a stretch whose least period exceeds 64. Such a stretch cannot be generated from any shorter period. 88.5% of `U_1` visits emit exactly one byte (`data/u1_visit_lengths.tsv`), so the walk already pays one visit per byte almost exactly where periodicity is absent.

### Correlation: GUID digits are i.i.d. uniform (`AT_IID`)

Across 106,440 held-out GUID tokens (106,425 wholly in `U_1`), the lag-`p` match rate of the 32 hex digits stays within **0.000705** of 1/16 at every lag `1..31` (train: 0.001343). The frozen tolerance was 0.004. The only departures from uniform are UUIDv4's fixed fields:
- the version digit (index 12) is `4` in 100,481 tokens, and the rest are spread evenly;
- the variant digit (index 16) is in `8..b` in 101,669 tokens.

So a GUID carries 122 random bits. Fixed bits are the only structure there, and no generating operation of any kind (periodic, arithmetic or algebraic) can produce the remaining digits. That turns the run-floor record's observation "GUIDs sit at an entropy floor" into a checked statement about the digits themselves, not about Open's runs.

### Bordered segments (correlation of the residual as words)

Of the 272,595 maximal `U_1` segments (mean length 65.0 B), 31 are bordered (0.011%; null 3.57%). The mean `p(w)/|w|` is 1.0000. The residual's segments are therefore almost all unbordered: they have no self-overlap and form single clumps. The cause is mainly how the segments are built: each one starts with the anchor 3-gram and ends just before the next anchor. This result says nothing further about periodicity, and it is recorded as such.

### Observation outside the frozen rule (no claim opened)

The residual's sequential structure is real, but it is sub-square.
- **Order `rho >= 1.5`, `Q = 256`:** 17.49% of `U_1` visits lie wholly in such tails, against 6.20% in the null. By class:
  - entity IDs: 68.7% (the same digits recur within 256 B);
  - UTF-8: 46.3%;
  - ASCII text: 20.2%;
  - GUIDs: 10.5%, against 7.0% in the null.
- **Order `rho > 1`, `Q <= 6`:** 27.7% of visits, against 15.8% in the null.

These are near-copies at a distance, short of a full period. They are the k-gram reuse that `residual-visit-contraction`'s `F1_lit_k2` dictionary already exploits (37.6% of visits in an oracle, and a scoped paid obstruction). They are not periodicity, and the frozen rule does not admit them.

### What this changes in the programme's picture

- Periodicity in the sense of squares, local periods and critical factorisation is now placed. It cannot touch Open's residual on Wikidata: the bound is 4.86% of `U_1` visits with an oracle, and 1.7 points above chance.
- GUID digits are certified i.i.d. at every lag, which closes generation for 31% of all Open visits.
- What is left of the residual's structure is order below 2, that is copies at a distance. Any future generating operation on `U_1` should be stated as a copy or dictionary operation priced against `residual-visit-contraction`'s load-conservation wall, not as a periodic one.
