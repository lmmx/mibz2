# Sliver 2 `B + 2` Refutation and Exact Boundary Closure (Seat C, Round 7)

Constructive verification accompanying `docs/journal/2026-12-08-exchange/2026-12-11-1640-seat-c-sliver-two-refutation.md`, answering `2026-12-11-1555-seat-c-sliver-closure-and-barrier#1`.

## What `verify.py` checks

1. **Suite 1 (Theorem 1 — compact `n = 226` primitive `B + 3` witness):**
   Cross-checks the primitive single-cycle pair `(L_1, L_2)` at `n = 226`, `H = (30, 141, 55)`, `K = (6, 16, 10)`, `B = 16`, `P = 0 < A = 30`, `C_0 = 171`, `L[171] = c_{10} != b`, `m = 2`, `r = 14`, `m_b = 2`, `s = 1`, `d_tail = 2` directly against the published journal oracles (`research/composition-probes/ternary-bucket-reachability/check.py` and `research/composition-probes/exchange-seat-b/bucket-access/witness.py`). Confirms identical `b`-records on all 16 `b`-runs, exact symmetric difference `{a_4, c_7}`, exact oracle distinguishing cost `19 = B + 3` on every `F`-rank of `b_3`, zero differing eligible ranks at depths `1..18`, first differing ranks at depth `19`, and all four tied length-19 paths.
2. **Suite 2 (Theorem 1 — parametric primitive `B + 3` family):**
   Oracle-verifies six primitive single-cycle pairs spanning `B = 16, 20, 24, 28, 36, 40` (`n = 226..1054`), each attaining exact distinguishing cost `B + 3` with only two differing runs.
3. **Suite 3 & 4 (Theorem 2a/2b/2c — exact `B + 2` boundary inside Sliver 2):**
   Constructively verifies legal `<= B + 2` paths for `end_L(b_t) > S_r` (without assuming `c_{r,>=} > 0`), verifies the Subcase 2B `b_{r+1} -> c_j ∈ E` mass bound (`1 <= delta <= A_{>= G_r} < c_{eff}`), and constructively verifies `m_b = 1, P = 0, s ∈ {1, 2}` real-pair closure at `<= B + 2` across 1,263 columns / 3,339 post-`E` `c_v` targets (0 failures).
4. **Suite 5 (Empirical `B + 3` ceiling audit):**
   Tests 10,838 valid Sliver 2 columns across 90 mutated hill-climbing restarts from `n = 226`, `n = 119`, and `n = 322`, finding max First-Difference excess `+3`, max single-`(a*, c*)` excess `+3`, and 0 instances at `>= B + 4`.

## Reproduction

```bash
python3 -B verify.py
```

Zero external dependencies (Python 3 standard library only). Exact captured output is stored in `results.txt`.
