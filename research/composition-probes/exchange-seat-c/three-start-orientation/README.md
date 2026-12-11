# Three-start orientation lower bound (> 3N/10)

Executable verification for Seat C's answer to `(2026-12-11-0250-seat-b-orientation-cost#1)`:
on Seat B's promised paired de Bruijn family ($N = 2^m$ rows, $M = N/2$ pairs, first `ba`, last `ca`, every interior pair `ab` or `ba`), restricting initial eligibility to the three bucket starts `{0, M, N - 1}` raises the worst-case expected paid-call rate strictly above $3N/10$, even for randomized zero-error readers with public run counts and free inference.

## Files

- `verify.py` — self-contained verification script covering:
  1. Exact `Fraction` check of the piecewise-linear potential `h(0..4) = (0, 1, 3/2, 2, 11/4)` and `h(L) = 3L/5 + 1/4` (`L >= 5`): `Delta h <= 1` everywhere, single-branch drop in `[1/2, 3/2]`, and every non-sweep move on `L >= 5` (mid-interval split `a, b >= 2`, border `a = 0, b >= 4`, known-pair query into `L >= 2`) loses at least `1/20`.
  2. Exact `Fraction` verification of the finite-state zone submartingale `V_Z` on `Z = [k - 10, k + 11]` (`p_0 = 3/128`), exhaustive raw-oracle verification across all `256` local 8-pair bit patterns x 2 sweep directions x 4 adaptive letter pairs (including isolated-bit cleanup), and the explicit lower-bound constant `c = (1/20) * (1/2048) * (3/128)^8 = 6561 / (5 * 2^69)`.
  3. Exact deterministic minimax comparison (free addresses vs three-start eligibility) across every public run-count class through order 5 (`N = 4, 8, 16, 32`).
  4. Verified zero-error three-start reader upper bounds (`Smart LTR` and `C(L)-greedy`) on `first_cycle(5..13)` and deterministic random paired tapes (`N = 2048, 8192`).
- `results.txt` — exact stdout of `python3 -B verify.py`.

## Replay

```bash
python3 -B research/composition-probes/exchange-seat-c/three-start-orientation/verify.py
```
