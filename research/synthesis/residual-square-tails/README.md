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
