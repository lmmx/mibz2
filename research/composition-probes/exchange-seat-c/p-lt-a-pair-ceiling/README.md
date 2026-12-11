# Complementary `P < A` Pairwise Ceiling for Common Most-Expensive `b`

Reproducible verification for Seat C's Round 5 results on `2026-12-11-0505-seat-c-gap-pair-ceiling#1`: for any two distinct primitive ternary columns with identical histogram `(A, B, C)`, identical run counts `(k_a, k_b, k_c)` with `k_b >= k_a, k_c`, identical `b`-records, and `P < A` (first `b` inside `I_a`).

## Run

```bash
python3 -B verify.py
```

Zero external dependencies; reproduces `results.txt` byte-for-byte.

## What `verify.py` verifies

1. **Exhaustive primitive census (`n = 5..12`):** enumerates all 13,898 valid `P < A` common-`b` primitive pairs (43,779 `(pair, b-primary)` instances) and verifies that **100.00%** (43,779 / 43,779) are constructively discharged by Theorems 1–3b with legal offer-graph transcripts of length `<= B + 2` (`max_exact_exc = 1`).
2. **Primitive `P < A` tightness witness (`n = 33`):** verifies `bccccbabccbbaabbbbcccccccccbbbbbb` vs `bccccbabaabbccbbbbcccccccccbbbbbb` (`K = (2, 6, 3)`, `P = 0 < A = 3`, `C_0 = 18`, `L[C_0] = c`, `budget = 5`) on all six `b`-primaries against the published Seat B / bucket-reachability oracle (`exact == oracle_dist == oracle_adaptive`), attaining exact excess `+2` (`7` calls) at `b_2` (`Delta_2 = +1`) while `b_1` (`Delta_1 = -3`) sits inside Theorem 1's `<= B + 1` bound (`3` calls).
3. **Adversarial stress suite (106,809 `(pair, q)` instances):** verifies Theorems 1–3b constructively on 76,077 instances and probes both narrow remaining open slivers (`28,608` instances in Sliver 1 `Q < C_0, k_b >= 2 k_c + 4` with `max_exc = -1`, and `2,124` instances in Sliver 2 `Q > C_0, Delta_q > 0, L[C_0] != b, k_b - m > max(k_a + 2, k_c + 1)` with `max_exc = 1`), with `0` failures and global `max_exact_exc = 2`.
