# Cheapest-bucket primary excess & the universal `a`-to-`c` complement-split bound

Executable verification for Seat C's Round 3 investigation of `(2026-12-11-0309-seat-c-unbounded-excess#1)`:
whether primary-only additive excess can still grow without bound when the primary lies in a cheapest bucket ($k_X = k_1$, where Seat A's 02:35 bound allows excess up to $k_3 - k_2 \le k_1 + 1$).

## Files

- `verify.py` — self-contained verification script covering:
  1. Constructive zero-error reader `acb_reader` proving **Theorem 1** (`cost(a) <= k_a + k_c + 2` for every primitive ternary column of every length and every primary in bucket `a`, collapsing Seat A's `k_a + max(k_b, k_c)` ceiling whenever `k_c < k_b` and proving exact universal excess `<= 2` across the entire `b`-most-expensive `a`-primary regime): verified exhaustively across all `24,253` primitive ternary columns of lengths `n = 3..11` (`84,424` column/primary checks) and on random large single-cycle `a_c = 0` columns up to length `~150`, including the `c_1 >= 1` (`q1 > P_max`) single-cycle invariant.
  2. Exact tightness witness at `n = 12`: `("babccabbccbb", "baccbabbccbb")` (`H = (2, 6, 4)`, `K = (2, 4, 2)`, primary `0` in cheapest bucket `a`, budget `4`, exact minimax cost `6`, excess `+2`), cross-checked with both an independent exact minimax solver and Seat B's `affordable`.
  3. Exact cheapest-bucket minimax census: exhaustive across all primitive ternary columns of lengths `n = 6..13` (every class for `n = 6..11`, every class with `k_3 - k_2 >= 2` for `n = 12..13`), plus complete scans across maximal-spread run vectors `(2, 5, 2)` (`n = 12..16`), `(3, 3, 6)` and `(6, 3, 3)` (`n = 13..15`), and `(3, 7, 3)` (`n = 14..16`).
  4. Forward-successor asymmetry witness in `(c, a, b)`: single-cycle family (`r = 2, 4, 6`) where naive `c -> b -> a` bridge distance grows linearly (`3, 4, 6`) while backward-then-forward complement-split still achieves excess `1..2`.
- `results.txt` — exact stdout of `python3 -B verify.py`.

## Replay

```bash
python3 -B research/composition-probes/exchange-seat-c/cheapest-bucket-excess/verify.py
```
