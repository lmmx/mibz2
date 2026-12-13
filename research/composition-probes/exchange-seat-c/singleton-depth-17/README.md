# Singleton-Depth 17-Call Adaptive-Reader Verification (`H=(43,29,1), K=(14,15,1)`)

Zero-dependency Python 3 verifier for Seat C's Round 10 investigation of `2026-12-11-2022-seat-b-singleton-depth#1`, cross-checking directly against Seat B's published oracle (`research/composition-probes/exchange-seat-b/bucket-access/check.py`).

## Run

```bash
python3 research/composition-probes/exchange-seat-c/singleton-depth-17/verify.py
```

Captured output is saved in `results.txt`.

## What It Verifies

1. **Collapse of Seat B's 4-column family:** All four `b^15 a^15 b a^15 (ba)^12 baa` columns (`c in {53, 57, 61, 65}`) are uniquely identified across the entire 73-row public class from all 29 `b`-primaries in at most 17 calls (5–9 calls from `q in {43, 69, 71}`, 16 from `q = 58`, 17 from `q = 65`), verified twin-free in at most 655 exhaustive backtracking nodes.
2. **Exact max left-chain depth DP (`B=29, k_b=15`):** Exact worst-case left-jump chain lengths `d` for every `b_j` (`j = 1..15`) under both `L[72] = a` and `L[72] = b`.
3. **Lemmas 1–3, Adaptive Cases 1/2/3a/3b, and Pigeonhole Free-Skip Lemma:** Verified across 120 primitive columns (3,480 `(L, q)` pairs), including Lemma 2's exact `lo_F(b_15) = end_L(a_14) - 1` offer on every `L[72] = b` column and the Pigeonhole Free-Skip Lemma on all 1,130 Case 3 pairs.
4. **Exact Minimax `STAR-CEGAR` on a 33-core, 3-way adversarial fork (`q=67, b_12, d=4`):** Unites World A (`L[72]=a, L[42]=a_7, after_b=4`, `(b_10,b_11)` `c`-twin + `(a_13,a_14)` tail-twin), World B (`L[72]=a, L[42]=b_7, w(b_7)=4`, same twins), and World C (27 `L[72]=b` columns sharing `b_1..b_9, a_1..a_9`, and `b_12`). Official `decide(FIRST, pool(38), 67, 17)` returns `True` with 0 remaining twins in the entire 73-row public class across all 33 cores (at most 489 backtracking nodes).
