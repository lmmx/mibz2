# Early-exit mirror descents: two unbounded single-cut traps and the Two-Cut Dichotomy

Zero-dependency verifier for the Seat C Round 16 turn (`docs/journal/2026-12-08-exchange/2026-12-12-0301-seat-c-mirror-early-exit.md`), resolving `2026-12-12-0154-seat-c-mirror-g-skip-bridge#1`.

## Replay

```bash
python3 -B research/composition-probes/exchange-seat-c/mirror-early-exit/verify.py
```

Captured output is recorded in [`results.txt`](results.txt).

## What `verify.py` checks

1. **Boundary closures:** `P < A` (including every `c_a > 0` column) costs `k_c + k_a`; `L[0] = a` has `0` primitive columns (`LF(0) = 0`, verified exhaustively on `n = 3..10`); single-step early exit (`len(ordered) == 1`) costs `k_c + k_a + 1`.
2. **Theorem 1 (Primitive Double-Shielded Nested `a`-Chain, `L = 2..6`):** `n = 139..861`, all `primitive() == True` with `k_b > k_a > k_c`, cross-checked with Seat B's `Column`/`Reader` and upstream `ternary-bucket-reachability/check.py` `prepare()`. Naive `[s_0, P)` `b`-fill requires exact BFS minimum escape `L + 1` (`+L` extra `a`-calls), whereas Hybrid Split at `X_1 = B^{(1)}.start` collapses all `L = 2..6` to `k_c + k_a + 2` (`0` escape calls).
3. **Theorem 2 & 3 (Primitive 3-Phase Spiral Ping-Pong, `R = 2..4`, and the Two-Cut Dichotomy):** `n = 1,466..6,611`, all `primitive() == True` with `k_b > k_a > k_c` in Regime 1 (`s_0 > h`). Fixed-cut Hybrid Split at `X_1 = B^{(1)}.start` forces exact `3R - 1` escape calls (`bbabb...` spiral, total `k_c + k_a + 3R + 1`: `+7, +10, +13`), whereas Hybrid Split at `X_2 = B^{(2)}.start` collapses every `R = 2..4` to `k_c + k_a + 5` (`2` escape calls).
4. **Exhaustive `n = 3..13` + random `n = 20..150` verification:** All `4,949` early-exit primitive ternary columns of lengths `3..13` and `447` random early-exit primitive columns (`n = 20..150`) satisfy `min(Split at X_1, Split at X_2) <= k_c + k_a + 3`, Regime 1's Two-Cut Dichotomy (`<= +5`), and Regime 2's `B^{(0)}`–`a_J` intersection lemma.
