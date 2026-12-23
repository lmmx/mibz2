# Separate Guardrail Follow-Up (`bench-factorial-sstar-guardrail-followup-i9`)

Registered 21 December 2026 **separately** from the frozen confirmation [`bench-factorial-sstar-confirm-i9`](../confirm/README.md), whose **`HOLD`** verdict stays untouched ([`frontier/deltas/2026-12-21-factorial-sstar-confirm-readback.md`](../../../../frontier/deltas/2026-12-21-factorial-sstar-confirm-readback.md)).

In `bench-factorial-sstar-confirm-i9`, both `default` and `jcc32` confirmed the Wikidata primary gain (`0.9542` D / `0.9627` J ×4 10T; `0.9533` D / `0.9440` J ×1 1T) and all unmultiplexed Comet Lake mechanism counters, but `default:runs_10t` (`1.01555 [0.98656, 1.04539]`, `hw = 0.0294`) crossed `#3822`'s `1.015` envelope by `0.00055` while `default:pattern_10t` (`1.00011 [0.97995, 1.02068]`, `hw = 0.0204`), `jcc32:runs_10t` (`1.00924`, `hw = 0.0163`), and `jcc32:pattern_10t` (`1.01286`, `hw = 0.0169`) were all unresolved at 1.5%.

## 1. Design (Longer Samples, Matching Streams, Alignment Check)

- **Arms:** `base` (`arm00_BASE`: `par-fused,worker-kernel-stack`) vs `cand` (`arm15_RBSM`: `par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2`).
- **Builds:** `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`), Rust `1.99.1`, scratch `--locked` build using [`runner.rs`](runner.rs) (separating `file_mult` from `inner_reps` so `--bench` and `--stat` run the exact same `x8` stream).
- **Cells (`ROUNDS=30`, paired AB/BA alternating by round parity):**

| Cell | Threads | `file_mult` | `inner_reps` | Approx timed window/sample | `stat_reps` (`perf stat`) |
|---|---:|---:|---:|---:|---:|
| `runs_10t` | 10 | 8 | 32 | ~64 ms (vs 2 ms) | 200 (~400 ms/group) |
| `pattern_10t` | 10 | 8 | 4 | ~105 ms (vs 26 ms) | 40 (~1.05 s/group) |

- **Pre-timing gates:** `#3820` `asm_check.py --require-h2` on all 4 binaries (`base` `""`, `cand` `"R,B,S,M"`); exact SHA-256 parity on `runs` (`x8`), `pattern` (`x8`), `onebyte`, and all malformed fixtures (1T & 10T).
- **Unmultiplexed Comet Lake `perf stat` (BOTH `runs_10t` and `pattern_10t`, BOTH `default` and `jcc32`):**
  - `PERF_GROUP_1`: `cycles,instructions,branch-misses,L1-dcache-load-misses,l2_rqsts.miss`
  - `PERF_GROUP_2`: `cycles,instructions,l2_rqsts.references,LLC-load-misses`
  - Required `>= 95%` enabled on `instructions`, `cycles`, and `branch-misses`.

## 2. Own Frozen Decision Rule

- **`STOP`:** any hard-gate failure (exactness/malformed mismatch, `#3820` `asm_check` failure, SHA-256/bytes/blocks mismatch, fallback, non-positive CPU/RSS, `< 15` paired rounds, or missing/multiplexed `< 95%` `instructions`/`cycles`/`branch-misses`).
- **`UNRESOLVED`:** any cell straddles `1.015` (`lo <= 1.015 < hi`) with `half_width > 0.010` (still unable to resolve 1.5%).
- **`RESOLVED_PASS`:** both `runs_10t` and `pattern_10t` have `gmean <= 1.015` in BOTH `default` and `jcc32`, and RSS `<= 1.10x`.
- **`ALIGNMENT_ARTIFACT`:** any `gmean > 1.015` occurs in `default` ONLY (`jcc32 <= 1.015` on that cell), AND `default` unmultiplexed `perf stat` on that cell shows `instructions <= 1.005` AND `branch-misses <= 1.015` (with RSS `<= 1.10x`).
- **`REAL_REGRESSION`:** any `gmean > 1.015` persists in `jcc32`, OR a `default`-only `gmean > 1.015` shows `instructions > 1.005` or `branch-misses > 1.015`, OR RSS `> 1.10x`.
