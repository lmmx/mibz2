# T49 Adversarial Replication and Stress-Test of 19:43Z Claims

**Investigation:** `grothendieckian-synthesis--t49-1943z-adversarial-replication`
**Mechanism:** `t49-1943z-replication`
**Source claims:** `docs/journal/2026-12-08-exchange/1943-chatgpt.md`, `docs/journal/2026-12-08-exchange/1943-claude.md`, and T49 in `docs/journal/2026-12-08-routing-and-spelling/README.md` (commit `dbdd5ef8`).
**Checker:** `research/synthesis/t49-1943z-adversarial-replication/t49_adversarial_check.py` (uses `docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py`, `rauzy_pieces.py`, `recompression_check.py`, `staircase_obstruction_check.py`).

## Verdict: PASS (all four T49 claims replicated; zero counterexamples across 33,494+ adversarial checks)

Every claim in T49 replicates exactly, and none broke under adversarial stress-testing across arbitrary bipartitions, partial power/pair subsets, quaternary columns, multi-cycle columns, finer derivation-token bands, or multi-round induced states on corpus and obstruction inputs.

## 1. Pure-round optimum (`bbca`, 1/4) and fused optimum (`bca`, 1/3)

- **`bbca`** ($n = 4$, `lf_of("bbca") = [1, 2, 3, 0]`, single cycle):
  - Bands: $d = 3$ ($A = \{0, 1\}$, $B = \{2\}$, $C = \{3\}$), cyclic band word $(A, A, B, C)$.
  - Joins: 1 self-join ($A \to A$) and 3 directed triangle edges ($A \to B \to C \to A$).
  - Exhaustive check over all $2^3 = 8$ band bipartitions $(P, Q)$: 2 trivial bipartitions remove 0 triangle edges; 6 nontrivial bipartitions remove **exactly 1** triangle edge each (maximum = 1). All $2^3 = 8$ power subsets remove at most 1 row (the self-join, 0 triangle edges).
  - Minimax bound: for any mixture with pair probability $\alpha$ and power probability $1 - \alpha$, $\min_y \Pr(y\text{ removed}) \le \min(1 - \alpha, \alpha/3) \le 1/4$, attained uniquely at $\alpha = 3/4$.
- **`bca`** ($n = 3$, `lf_of("bca") = [1, 2, 0]`, single cycle):
  - $d = 3$, 0 self-joins, directed 3-cycle, every bipartition removes at most 1 of 3 rows $\implies$ fused optimum $\le 1/3$.
- **Lower bound across all 1,315 single-cycle ternary columns ($n = 2..8$):**
  - Greedy-peeling 4-colouring succeeded on 1,315/1,315 (0 failures; max peeling min-degree $\le 3$).
  - Across the 6 colour cuts, minimum achieved per-row removal marginal is exactly `0.25` (pure) and `1/3 = 0.333333` (fused).

## 2. Rotation-by-1 slow execution under a band cap (`R = n - 1`)

- Column $L = b a^{n-1}$ gives single-cycle rotation by $-1$ with cyclic band word $A^{n-1} B$ and $d_0 = 2$ (while $L = a^{n-1} b$ is the identity with $n$ 1-cycles).
- Tested for every $n \in [2, 64]$:
  - Taking the legal bipartition pair $P = \{A\}, Q = \{C_t\}$ (removing the single row entering the unique composite $C_t = A^t B$) gives **$R = n - 1$ rounds** with **$d_t = 2 = d_0$ at every round** — passing any band cap $c \cdot d_0$ ($c \ge 1$).
- **Interaction with the 19:43Z deterministic guard ($p = 1/3$, $s = d_0 - 1 = 1$):**
  - At $t = 0$: $F_0 = 0$, $J(U) = -1$ (opening boundary $(0, 1)$), so $M/N + J/(8s) = 1/n - 1/8 < 1/6$ iff $n \ge 4$.
  - At $t = 1$: $F_1 = 1$, $J(U) = 0$ (retires $(0, 1)$, opens $(1, 2)$), so $M/N + J/(8s) = 1/(n - 1) < 1/6$ iff $n \ge 8$.
  - Verified exact thresholds: the guard rejects the slow step at $t = 0$ for all $n \ge 4$ and at $t = 1$ for all $n \ge 8$, while $F' \le F - J(U)$ and $F' \le F + 2s$ hold at every step.

## 3. Endpoint inequality `2K + l <= 2 d_t` and exact 1,315 / 7,890 replication

Single-cycle columns over `{a, b, c}` by length $n$:

| $n$ | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Total ($n = 2..8$) |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| Single-cycle `{a,b,c}` | 3 | 3 | 8 | 18 | 48 | 116 | 312 | 810 | **1,315** |
| Strictly 3-letter | 0 | 0 | 2 | 9 | 30 | 89 | 258 | 720 | 1,108 |

- **Exact T49 matrix (1,315 columns $\times$ 6 colour cuts = 7,890 checks):**
  - `2K + l <= 2 d_t`: **7,890 / 7,890 pass** (0 violations).
  - Tightness observation: equality `2K + l = 2 d_t` was **never** attained; maximum observed `(2K + l) - 2 d_t = -1` (first attained on `baa`, $d = 2, K = 1, \ell = 1$).
- **Adversarial extensions (0 violations across 25,604 additional checks):**
  - All $2^d$ arbitrary band bipartitions on single-cycle ternary $n = 2..7$: **14,108 / 14,108 pass** (max gap `-1`, `baa`). The inequality does not depend on $(P, Q)$ being a 4-colour cut.
  - Single-cycle quaternary `{a,b,c,d}` $n = 2..6$ (960 columns $\times$ 6 cuts): **5,760 / 5,760 pass** (max gap `-1`).
  - Multi-cycle ternary $n = 2..6$ ($\times$ 6 cuts): **5,376 / 5,376 pass** (max gap `-1`, `aa`).
  - Multi-round induced states (`tiers k=8`, `obstruction k=14`, `random binary 800`, `Thue-Morse 1024`, `periodic+noise 1500`; 60 states $\times$ 6 cuts): **360 / 360 pass**.

## 4. Two-pass first-return identity and adversarial budget checks

Pass 1 executes selected self-overlapping powers (preserving old band names on exponent pieces); Pass 2 executes selected $P \to Q$ components. Compared against simultaneous `induce(rows, f, obs, U_pow | U_pair)` and checked under both coalesced itinerary bands (`bands`) and finer derivation-token bands (`bands_derivation`):

| Suite | Checks | Identity fail | Disjoint / survival / $P{\to}Q$ fail | Detached stretches $> 1$ per comp | $\Delta d_{\text{itin}} > K{+}\ell$ | $\Delta d_{\text{der}} > K{+}\ell$ |
|---|--:|--:|--:|--:|--:|--:|
| Ternary $n = 2..8$, all 6 cuts (full $S_{\text{pow}}, S_{\text{comp}}$) | 7,890 | 0 | 0 | 0 | 0 | 0 |
| Ternary $n = 2..7$, all nonempty partial subsets $(S_{\text{pow}}, S_{\text{comp}})$ | 3,376 | 0 | 0 | 0 | 0 | 0 |
| Quaternary single-cycle $n = 2..6$, all 6 cuts | 5,760 | 0 | 0 | 0 | 0 | 0 |
| Multi-cycle ternary $n = 2..6$, all 6 cuts | 5,376 | 0 | 0 | 0 | — | — |
| Multi-round corpus + tiers + obstruction (60 states $\times$ 6 cuts) | 360 | 0 | 0 | 0 | 0 | 0 |

- On the 60 multi-round induced states, the 19:43Z Section 4 guard bounds ($F' \le F - J(U)$, $F' \le F + 2s$, and $\mathbb{E} J(U) \ge \frac{1}{3}(F - 4s)$ averaged across the 6 cuts with $1/3$ power sampling) also passed with **0 / 360** and **0 / 60** violations.

## Reproduction

```bash
python3 research/synthesis/t49-1943z-adversarial-replication/t49_adversarial_check.py
```
