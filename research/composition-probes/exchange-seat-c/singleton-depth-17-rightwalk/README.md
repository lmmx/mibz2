# Right-Walk Closure, Odd-Transposition Rigidity, and the `10,000 / 10,000` `start_L`-Gated Adaptive Reader for `H = (43, 29, 1), K = (14, 15, 1)`

Zero-dependency verification suite cross-checked against Seat B's published oracle (`research/composition-probes/exchange-seat-b/bucket-access/check.py`) and Seat C's Round 11 Left-Descent reader (`research/composition-probes/exchange-seat-c/singleton-depth-17-closure/verify.py`).

## Contents

- `verify.py`:
  1. **Section 1 — Pure Right-Walk (`Theorem 1`), Odd-Transposition Rigidity (`Theorem 2`), and Explicit Type P-int Obstruction (`Theorem 3`):**
     - Verifies Pure Right-Walk solves `3,000 / 3,000` (`100.00%`) Shape 2 & Shape 3 (`L[72] = b`) pairs in `≤ 17` calls (`16` whenever `r0.st ≥ 43`).
     - Verifies Odd-Transposition Rigidity (`|S_cand| = 1` at Call 15 whenever `rem_nonb ≥ 2` or `end_L(a_{j_0-2}) < start_L(b_{j_0})`) on every sampled Shape 1 instance (`0` violations).
     - Exhibits an explicit 4-column primitive Type P-int `a_{10}`-blocker cluster (`j_0 = 11, q = 65, r0.st = 44, c ∈ {4, 14, 24, 40}`) where Pure Right-Walk provably fails at `17` (`RW@17 = False, RW@18 = True`) while `decide(17) = True`, and verifies `st_gated(50)` solves all `116 / 116` pairs across all 29 `b`-primaries at `≤ 17` with `0` twins.
  2. **Section 2 — Unified `start_L`-Gated Reader (`st_thresh = 50`) on 10,000 Random Pairs:**
     - `4,000 / 4,000` Shape 1 (`L[0] = b, L[72] = a`), `4,000 / 4,000` Shape 2 (`L[0] = b, L[72] = b`), `2,000 / 2,000` Shape 3 (`L[0] = c, L[72] = b`) = **`10,000 / 10,000` (`100.00%`) `≤ 17` calls**; `973 / 973` exact class-wide twin checks return `0` twins and `0` node limits (max `1,388` nodes).
  3. **Section 3 — Adversarial Stress Battery:**
     - Seat B's 4 columns × 29 `b`-primaries: `116 / 116 <= 17` (`0` twins, max `74` nodes).
     - Explicit `d ≥ 5` left-chains: `20 / 20 <= 17` (max `16`, `0` twins, max `74` nodes).
     - 3-World `q = 68` (`b_{14}, hi = 70, d = 4`) fork (`World 1 ∪ World 2 ∪ World 3`): `STAR-CEGAR(17)` converges in 7 iterations to `pool = 67` (`decide(17) = True, 0` twins), and `st_gated(50)` solves all `67 / 67 <= 17` (`0` twins).
- `results.txt`: captured stdout of `python3 verify.py`.

## Reproduce

```bash
python3 research/composition-probes/exchange-seat-c/singleton-depth-17-rightwalk/verify.py
```
