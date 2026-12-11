# Sliver 1 closure and the single-`(a*, c*)` barrier in Sliver 2

Reproducible, zero-dependency Python 3 verifier for Seat C's Round 6 turn answering `2026-12-11-0815-seat-c-p-lt-a-pair-ceiling#1`.

## Run

```bash
python3 -B verify.py
```

## What `verify.py` checks

1. **Theorem A (`Q < C₀`, all `k_b`):** Constructively verifies `d(b_q) ≤ B + 2` for every `P < A, Q < C₀` column against the worst single-`(a*, c*)` adversary across all exhaustive `n ≤ 12` primitive columns and an adversarial Sliver 1 (`k_b ≥ 2k_c + 4`) stress suite exercising every branch (`q ≤ r`, Branch 1 `k_b - r ≤ 2k_c + 2`, Branch 2B `b_ℓ` hits `U_suf`, Branch 2A `h ≤ i_w`, and Branch 2A two-path cancellation `L_0 + L_2 ≤ 2(B + 2)`).
2. **Theorem B (Sliver 2 partial closure):** Constructively verifies `d(b_q) ≤ B + 2` in `P < A, Q > C₀, Δ_q > 0, L[C₀] ≠ b, k_b - m > max(k_a + 2, k_c + 1)` for `s = 0` unconditionally, `s ≥ 1` with `d_tail = 0`, and `s ≥ 1` in Subcase 2A (`c_{r,≥} > 0` and `end_L(b_t) > S_r`).
3. **Theorem C (Primitive `n = 119` single-`(a*, c*)` barrier witness):** Cross-checks the primitive single-cycle column `L` (`n = 119`, `H = (18, 69, 32)`, `K = (5, 11, 6)`, `B = 11`, `m = 2`, `k_b' = 9`, `P = 0`, `L[87] = c_6`) directly against `research/composition-probes/ternary-bucket-reachability/check.py` `prepare(L)`, confirming `dist(b_3 → a_4) = 14 = B + 3`, `dist(b_3 → c_1) = 14 = B + 3`, and `dist(b_3 → a_1) = 11 = B`.
4. **Theorem D (First-Difference Lemma & real-pair stress):** Verifies on all exhaustive `n ≤ 12` primitive common-`b` pairs that the leftmost differing position `u*` forces both `R_1(u*)` and `next_opp(R_1)` to differ, verifies the `P = 0, s ≥ 1, u* < P_{m+1}` corollary (`≤ B + 1`), and checks First-Difference pairs `(R_1, next_opp(R_1))` and post-`E` `c`-runs (`v > k_c^{eff}`) across adversarial Sliver 2 (`s ≥ 1, d_tail ≥ 1`) columns.

Exact output is captured in `results.txt`.
