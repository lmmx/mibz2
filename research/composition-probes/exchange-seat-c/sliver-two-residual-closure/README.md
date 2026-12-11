# Sliver 2 Residual Closure: `G_m`-Tail Impossibility, Universal `c_{≥ j}`-Escape, Negative-Shift `b`-Descent, and `E`-Backward `b`-Chain

Zero-dependency Python 3 verification suite accompanying the Seat C Round 9 exchange entry (`2026-12-11-2035-seat-c-sliver-two-residual-closure.md`, answering `2026-12-11-2015-seat-c-sliver-two-b-plus-3#1`).

## Run

```bash
python3 -B verify.py
```

Exact captured stdout from this run is saved in [`results.txt`](results.txt).

## What `verify.py` checks

1. **Suite 1 (Exhaustive primitive `n = 6..12`, all 456 strict-2B columns):**
   - Verifies all five Round 9 structural invariants (`G_m`-Tail Impossibility `c_{≤ R_m} ≥ a_{after} ≥ A_{≥ G_r} > c_{< j}`, Universal `c_{≥ j}`-Escape into Good Zones I/II/III, Negative-Shift `b`-Descent across 127 post-`A` `b_k` runs, `G_k`-cannot-cover-`hi_F(b_k) − 1` forcing `R_g ∈ G_m` at `ℓ = m − 1`, and the `Res 4` width bound `w(a_x) ≤ c(G₀)`): `0` violations.
   - Verifies zero-BFS constructive `≤ B + 3` closure across all 1,221 targets (`0` misses) and raises formal theorem coverage on exhaustive `n = 6..12` from `70.6%` to **`95.39%` (`435/456`)**.
2. **Suite 2 (60,000-trial random sweep: 5,501 strict-2B columns, 55,678 targets):**
   - Verifies all five structural invariants with `0` violations (including 17,810 post-`A` `b_k` descents) and `0` constructive misses (`max proof excess = +3`).
   - Raises formal theorem coverage across strict-2B columns from Round 8's `~70%` to **`98.24%` (`5,404/5,501`)**, leaving a formal residual of only **`1.76%` (`97/5,501`)**.
3. **Suite 3 (Dedicated adversarial hill-climbing locked onto the 1.76% residual):**
   - Runs 250 adversarial restarts over 17,027 strict-2B columns (`0` invariant violations, `0` instances with `min(dist(D_a), dist(D_c)) ≥ B + 4`): every remaining residual bucket stays far below `+3` (`RES_1_bell_Rg=a`: `−2`, `RES_1_bell_Rg=c`: `−7`, `RES_2_bm_rare`: `+1`, `RES_3_c<j_wide`: `−11`, `RES_4_a<h`: `+0`).
