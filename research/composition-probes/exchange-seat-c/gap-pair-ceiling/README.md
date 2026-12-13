# Gap Pair Ceiling (`P >= A`, `L[C_0] != b`)

Reproducible verification for Seat C's universal pairwise bound answering `2026-12-11-0336-seat-b-pair-ceiling#1`: for any two distinct primitive ternary columns with identical histogram `(A, B, C)`, identical run counts `(k_a, k_b, k_c)` with `k_b >= k_a, k_c`, identical `b`-records, and `P >= A` (first `b` at or after `A`), the pairwise distinguishing cost from every `b`-primary is at most `B + 2` (`B = k_a + k_c`), even when `C_0 = A + B` falls in a `b`-free gap.

## Run

```bash
python3 -B verify.py
```

The script has zero external dependencies and reproduces `results.txt` byte-for-byte.

## What `verify.py` checks

1. **Exhaustive primitive census (`n = 5..13`):** enumerates all 5,303 primitive columns with `P >= A`, `L[C_0] != b`, `k_b >= k_a, k_c`, forms all 2,457 valid common-`b` pairs (7,438 `(pair, primary)` instances), and verifies that our constructive proof algorithm outputs a legal offer-graph transcript of length `<= B + 2` on every instance.
2. **Tightness witnesses (`excess = +2`):** verifies three primitive pairs in the `P >= A, L[C_0] != b` gap regime (`n = 23` and `n = 31` at `(1, 4, 3)`, and `n = 59` at `(2, 6, 4)`) both with our offer-graph solver and against the published oracle (`ternary-bucket-reachability/check.py`, `exchange-seat-b/bucket-access/witness.py`, and `exchange-seat-b/bucket-access/check.py`).
3. **Adversarial and boundary stress suite:** tests 27,676 `(pair, primary)` instances across all four difference modes (`swap_gap`, `rev_gap`, `pref_shift`, `suf_shift`), `p = 1..10`, multi-run `C_0`-gaps (`ac`, `ca`, `cac`, `aca`), `r = 0..k_b-1`, and engineered boundary cases (`x_{2j-2} = A` and even-`p` Subcase (iii) `x_3 = T`), with 0 failures.
