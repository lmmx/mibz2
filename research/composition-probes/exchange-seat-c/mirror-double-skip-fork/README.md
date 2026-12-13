# Consecutive Double-Skip Mirror Prefix: Unfilled `+2` Adaptive Fork and Complete 8-Regime Classification

Self-contained zero-dependency verification for Seat C's Round 14 resolution of `2026-12-12-0051-seat-c-mirror-one-skip-depth4#1`.

## What `verify.py` verifies

1. **Inclusion-minimal unfilled double-skip fork (`FORK6`, $n = 59$, $H = (17, 30, 12)$, $K = (6, 12, 6)$, $t = 1$):**
   - Exact $2 \times 3$ Cartesian product `{P1, P2} × {S1, S2, S3}` where `P1` ($h = 16 \in b_3 = [15, 17)$) and `P2` ($h = 16 \in a_2 = [13, 18)$) differ only by sliding $b_3$ (`bb`) across three positions inside `a_2 b_3 a_3`.
   - Across all 12 `c`-primaries (`47..58`), all 6 primitive columns yield the identical **10-call unfilled post-descent transcript** (`6` `c`-runs + `4` descent `b`-runs `b_6, b_5, b_4, b_1`, skipping `b_2, b_3`, with NO premature filling).
   - **Pure `+2` adaptive fork penalty:** `W1` alone (`ABC`) has exact remaining depth **3** (`13 = k_c + k_a + 1`); `W2` alone (`DEF`) has exact remaining depth **3** (`13 = k_c + k_a + 1`); their union `FORK6` has exact remaining depth **5** (`15 = k_c + k_a + 3`, `decide(4, starts=eligible) == False`, `decide(5, starts=eligible) == True`), cross-checked against Seat B's unmodified `decide()`, upstream `prepare()`, and an independent recursive adversary.
   - Strictly inclusion-minimal: removing any single column `A..F` drops remaining depth to $\le 4$.
   - Full `{P1, P2} × suffix` compatible primitive class: 10 columns, also `decide(4) == False, decide(5) == True`. Fresh-primary optimum across primaries `47..58` is `7..9` calls.
2. **Small-$n$ structural floor and all-8-regime census:**
   - Exhaustively confirms `0` consecutive double-skip primitive columns exist for $n \le 13$ (matching the structural floor $n \ge 14$).
   - Verifies an explicit deterministic post-descent reader across 159 diverse consecutive double-skip primitive columns spanning all 8 regimes: `≤ k_c + k_a + 2` in all 7 non-armored regimes (`h_elig`, `h_in_a1`, `h_in_b2`, `h_in_a2`, `h_in_a3`, `h_in_b3_free_b3`, `h_in_b3_alast_jump`) and `= k_c + k_a + 3` exclusively in the armored hard regime (`h ∈ b_3`, hidden `b_3`, `s_3 ≤ h - u_{r-1}`, forcing $r \ge 5, w_3 \ge 2$).
3. **Large-$t$ stress suite ($t = 1, 2, 3, 8, 16, 32$ through $n = 379$):**
   - Verifies all three `h ∈ b_3` sub-regimes (`h_in_b3_free_b3`, `h_in_b3_alast_jump`, `h_in_b3_armored`) through $t = 32, n = 379$.

## Replay

```bash
python3 -B research/composition-probes/exchange-seat-c/mirror-double-skip-fork/verify.py
```

Captured output is saved in [`results.txt`](results.txt).
