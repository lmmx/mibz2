# Universal Constant-`+4` `a_{g+2}`-Bridge Theorem and Unified `b_r.end < P` Mirror Reader

Self-contained zero-dependency verification for Seat C's Round 15 resolution of `2026-12-12-0114-seat-c-mirror-double-skip-fork#1`.

## What `verify.py` verifies

1. **Universal Constant-`+4` `a_{g+2}`-Bridge Theorem (refuting linear $\Theta(g)$ growth!):**
   - For ANY $g \ge 1$ consecutive skipped prefix `b`-runs $b_2, \dots, b_{g+1}$ in the final mirror-descent step $b_{g+2} \to b_1$ (with no gap immediately above $b_{g+2}$):
     - **Lemma 1 (`a_{g+2}` Coverage & Width):** Whenever $h \in b_j$ ($2 \le j \le g + 1$) and $b_j$ is hidden from $b_{g+2}$, we have $r \ge g + 3$, $\sum_{i=j}^{g+1} w_i \le u_{g+2}$, $a_{g+2}.\text{lo} < s_j \le s_{g+1}$, and $a_{g+2}$ directly offers `b_j.lo`.
     - **Lemma 2 (Guaranteed Eligibility of Any Swallowing `b_k`):** If an unpaid skipped `b`-run $b_k$ ($2 \le k < j$) swallows $a_{g+2}$'s entire domain (width $u_{g+2}$), then $w_k \ge u_{g+2}$, forcing $b_k.\text{lo} < b_{g+2}.\text{lo} - u_{g+2} \le s_{g+2} + w_{g+2}$, so `b_{g+2}` ALWAYS offers `b_k.lo` for free.
   - Consequence: an explicit deterministic known-$g$ post-descent reader achieves **$\le k_c + k_a + 2$** for $g = 1$ (and $g = 2, r = 5$), **$\le k_c + k_a + 3$** whenever $a_{g+2}$ is not far-swallowed ($k \le j - 2$ with both $b_{j-1}$ and $b_j$ hidden), and **$\le k_c + k_a + 4$ universally for all $g \ge 1, t \ge 1$**.
   - Explicit primitive `swallow_far_plus4` witness at $n = 49, g = 3, r = 7, t = 1$ (`SWALLOW_FAR_49`: `b_2 = [11, 14)` swallows `a_5 = [11, 14)`, both `b_3` and `b_4` hidden, `b_2.lo ∈ eligible`, known-$g$ and blind both pay `+4`).
2. **Unified `b_r.end < P` & 100% Blind Pure-Complement Reader (`n = 3..13` exhaustive):**
   - Handles `len(ordered) == 1` (`P → b_1` via `enumerate(0)` in `k_c + k_a + 1`), `b_r.end < P`, `L[P - 1] ∈ {a, b}`, arbitrary top-skips before `P`, arbitrary interior gaps, and arbitrary $g \ge 0$ with **zero peeking at `column.records`** and **zero reliance on public `k_a`**.
   - Exhaustively verified on **all 23,848 `b_1`-reaching primitive columns (86,230 `c`-primary traces)** for $n = 3..13$: `100% ≤ k_c + k_a + 2` for all $g \le 1$, `100% ≤ k_c + k_a + 4` for $g = 2$.
3. **Large-$g$ stress verification ($g = 1, 2, 3, 4, 5, 6, 8, 12, 16$ through $n = 298$):**
   - 414 primitive columns verified across both readers (`44` direct `a_{g+2}`-bridge jumps exercised; known-$g$ max `+3`, blind max `+4`; all `8 / 8` $g = 2, r = 5$ columns `≤ +2`).

## Replay

```bash
python3 -B research/composition-probes/exchange-seat-c/mirror-g-skip-bridge/verify.py
```

Captured output is saved in [`results.txt`](results.txt).
