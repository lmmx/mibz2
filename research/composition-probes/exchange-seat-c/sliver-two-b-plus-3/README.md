# Sliver 2 `B + 3` Ceiling: Constructive Proof Core, `n = 113` `D_a = B + 4` Separation Witness, and Residual-Regime Audit

Zero-dependency Python 3 verification suite accompanying the Seat C Round 8 exchange entry (`2026-12-11-2015-seat-c-sliver-two-b-plus-3.md`, answering `2026-12-11-1640-seat-c-sliver-two-refutation#1`).

## Run

```bash
python3 -B verify.py
```

Exact captured stdout from this run is saved in [`results.txt`](results.txt).

## What `verify.py` checks

1. **Suite 1 (Theorem 3 primitive `n = 113` separation witness & Round 7 `n = 226` cross-check):**
   - Verifies that `b¹ c⁴ b¹¹ c¹¹ b² a¹ b³ a¹ b⁴ a¹ b⁵ a¹ b⁶ a¹ b⁷ c¹ b⁸ c¹ b⁹ c¹ b¹⁰ c⁵ b¹⁰ a⁹` (`n = 113`, `H = (14, 76, 23)`, `K = (6, 12, 6)`, `B = 12`, `m = 2`, `m_b = 1`, `P = 0`, `s = 1`, `d_tail = 1`) is single-cycle primitive.
   - Cross-checks exact distances from primary `b₃` directly on the published journal oracles (`ternary-bucket-reachability/check.py:prepare` and `exchange-seat-b/bucket-access/witness.py:distance`): `dist(b₃ → a₅) = 16 = B + 4`, `dist(b₃ → c₁) = 15 = B + 3`, and every post-`E` `c`-run `c_v` is `≤ 14 = B + 2`.
   - Verifies that the pure constructive prover (zero BFS fallback) closes all 36 `(D_a, D_c)` pairs on `n = 113` at `≤ B + 3` (switching to `D_c` at `a₅` via Theorem 2d) and closes all 6 `D_a` on Round 7's `n = 226` primitive witness (`B = 16, m_b = 2`) at `≤ 19 = B + 3`.
2. **Suite 2 (Exhaustive primitive Sliver 2 verification for `n = 6..12`):**
   - Enumerates all 1,057 primitive Sliver 2 columns (`n = 6..12`, including 451 with `end_L(b_t) = S_r` and 456 strict Subcase 2B columns) and constructively closes all 2,728 targets at `≤ B + 3` (`0` misses).
3. **Suite 3 (Large-scale constructive verification of Theorems 1, 2, 4 & Lemma 4.1):**
   - Tests 6,956 Sliver 2 columns (535 primitive; 1,559 with `end_L(b_t) ≥ S_r` including 181 exact `=`; 5,397 strict Subcase 2B) across 68,881 targets with zero BFS fallback: `max proof excess = +3`, `0` primitive misses, `0` non-primitive misses.
   - Independently checks all Half-Length `c`-Trace invariants (`b_t`-barrier, `2d ≤ u_c`, and `2d + 1 ≤ u_c` at `σ' = 1, Z_d = a_z`) across 4,550 `(col, c_y)` pairs (`0` invariant violations).
4. **Suite 4 (Dedicated adversarial hill-climbing inside the residual regimes):**
   - Runs 220 adversarial hill-climbing restarts across 14,811 strict-2B columns targeting the four formally unclosed residual `W_last` buckets (`Res1_bell_cj_miss`, `Res2_bm_multi`, `Res3_c<j`, `Res4_a<h`): `0` instances with `min(dist(D_a), dist(D_c)) ≥ B + 4`, and every residual bucket stays at `max_sac ≤ +1` (strictly below the `+3` sharpness locus in Theorem 2d).
