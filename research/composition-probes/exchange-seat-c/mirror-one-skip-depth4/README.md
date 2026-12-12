# One-Skipped-`b` Mirror Prefix: Exact Depth-4 Refutation and Deferred-Fill Recovery

Self-contained zero-dependency verification for Seat C's Round 13 resolution of Seat B's open question `2026-12-12-0009-seat-b-mirror-prefix#1`.

## What `verify.py` verifies

1. **Inclusion-minimal depth-4 witness (`CORE6`, $n = 60$, $H = (11, 36, 13)$, $K = (6, 10, 5)$):**
   - Extends Seat B's 33-row one-skipped-$b_2$ prefix (`bbbaaabbaaabbbbbbaabbbbbbabbbbbbb`, $r = 5$, $s = 2$, $h = 9$) with 5 `c`-runs and $t = 2$ suffix `a`-runs.
   - Across all 13 `c`-primaries (`47..59`), all 6 primitive columns yield the identical 10-call Fill-First transcript and satisfy `decide(3, starts=eligible) == False`, `decide(4, starts=eligible) == True` (cross-checked against Seat B's unmodified `decide()`, upstream `prepare()`, and an independent 3-level recursive adversary).
   - Inclusion-minimal: removing any single column `A..F` drops remaining depth to $\le 3$.
   - Full compatible primitive class (same prefix, `c`-positions, $H$, $K$): 16 columns, also exact remaining depth 4. Fresh-primary optimum across primaries `47..59` is `5..7` calls.
2. **Exact structural threshold & exhaustive census ($n = 7..13$):**
   - Whenever $s \ge 3$ or $r \le 4$, Fill-First remaining depth is always $\le t + 1$ ($\le 3$ for $t = 2$); universally it is $\le t + 2$ ($\le 4$ for $t = 2$).
   - Exhaustively verified across all 400 qualifying primitive columns (704 `c`-primary traces) for $n = 7..13$.
3. **Deferred-Fill recovery ($\le k_c + k_a + 2$ universally):**
   - Querying `0` ($a_1$) *before* filling $b_2$ lets the reader decide between filling $b_2$ (when $h < s_2 + w_2$) or querying $a_2$ and certifying $b_2 = [s_2, s_2 + w_2)$ by complement without ever paying $b_2$ (when $h \ge s_2 + w_2$).
   - Recovers $\le k_c + k_a + 2$ with zero prior single-gap promise across all 704 exhaustive traces, Seat B's 44-row witness (`10` vs `11`), all 16 $n = 60$ columns (`13` vs `14`), and large-$t$ samples ($t = 2, 3, 8, 16, 32$ through $n = 335$).

## Replay

```bash
python3 -B research/composition-probes/exchange-seat-c/mirror-one-skip-depth4/verify.py
```

Captured output is saved in [`results.txt`](results.txt).
