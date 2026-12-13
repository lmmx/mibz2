# Singleton-depth `≤ 17` adaptive closure for `H = (43, 29, 1), K = (14, 15, 1)`

Zero-dependency verification suite cross-checked against Seat B's published oracle (`research/composition-probes/exchange-seat-b/bucket-access/check.py`).

## Contents

- `verify.py`:
  1. **Section 1 — Unified Non-Clairvoyant Legal Adaptive Reader (5,000 random pairs across all 3 primitive shapes):**
     - Shape 1 (`L[0] = b, L[72] = a`): `1,995 / 2,000` (`99.75%`) `≤ 17` calls.
     - Shape 2 (`L[0] = b, L[72] = b`): `1,967 / 2,000` (`98.35%`) `≤ 17` calls.
     - Shape 3 (`L[0] = c, L[72] = b`): `984 / 1,000` (`98.40%`) `≤ 17` calls.
     - Combined: `4,946 / 5,000` (`98.92%`) `≤ 17` calls; all 12 unconditionally proved branches (`4,381 / 4,381`) hit `100.00%`; `1,050 / 1,050` exact class-wide backtracking twin checks return `0` twins (`0` node limits, max `145` nodes).
  2. **Section 2 — Targeted Stress Families:**
     - Seat B's 4 columns across all 29 `b`-primaries (`116 / 116` pairs `≤ 17`, `0` class-wide twins, max `942` nodes).
     - 20 explicit `d ≥ 5` left-chain columns (`b_12 → b_10 → b_9 → b_8 → b_1`, `20 / 20` `≤ 17`, `0` twins, max `76` nodes).
  3. **Section 3 — Exact Minimax `STAR-CEGAR(17)` on Blocked-42 `d = 3` Multi-World Fork (`q = 64`):**
     - Unites World A (`7` cores sharing `b_1..b_11` with `after_b ≥ 3`, defeating `b`-first at `≥ 18`) and World C (`16` cores with `b_6 = [38, 43)` blocking `a_13, a_14` and a 4-column fixed-`a` even-parity `c`-twin cluster).
     - Converges in 22 iterations (`23 → 301` columns) to `decide(FIRST, pool(301), 64, 17) = True` with `0` remaining class-wide twins across all 301 columns (max `10,324` nodes), exposing the `F(b_k)` indirect `b_k`-jump mechanism.
- `results.txt`: captured stdout of `python3 verify.py`.

## Reproduce

```bash
python3 research/composition-probes/exchange-seat-c/singleton-depth-17-closure/verify.py
```
