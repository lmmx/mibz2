# Frozen `S*` Paired Confirmation (`bench-factorial-sstar-confirm-i9`)

Frozen before data collection, 21 December 2026. Confirms the winning combination `S* = {R, B, S, M}` = `arm15_RBSM` selected by the completed Resolution-V factorial (`bench-factorial-v5-i9`, [`frontier/deltas/2026-12-21-factorial-v5-readback.md`](../../../../frontier/deltas/2026-12-21-factorial-v5-readback.md)) against `arm00_BASE` in both builds, with unmultiplexed Comet Lake `perf stat` counter verification.

## 1. Arms & Builds

- **`base` (`arm00_BASE`):** `par-fused,worker-kernel-stack`
- **`cand` (`arm15_RBSM`):** `par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2` (`P` / `elim-pair33` excluded; `F` / `atlas-fused-seal-wire` and `X` / `spell-xmm8` excluded)
- **Builds:** `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`), Rust `1.99.1`, scratch `--locked` build using [`research/retained-rank-stack/runner.rs`](../../../retained-rank-stack/runner.rs) (zero checkout mutation).

## 2. Exact Registered Cells & Repetitions

Identical to `bench-retained-rank-stack-i9` (`ROUNDS=12`, `STAT_REPS=10`, paired AB/BA order alternating by round parity — **no modified repetitions and no added cells**):

| Cell | Threads | Corpus | Inner reps/sample | Role |
|---|---:|---|---:|---|
| `wikidata_x4_10t` | 10 | `wikidata-x4.bz2` | 1 | Primary objective |
| `wikidata_x1_1t` | 1 | `corpora/wikidata.bz2` | 1 | Primary objective |
| `text_10t`, `text_1t` | 10, 1 | `text.bz2` | 8 | Primary trade-off (`#3822` 1.5% envelope) |
| `runs_10t`, `runs_1t` | 10, 1 | `runs.bz2` | 8 | Secondary guardrail (`#3822` 1.5% envelope) |
| `pattern_10t`, `pattern_1t` | 10, 1 | `pattern.bz2` | 8 | Secondary guardrail (`#3822` 1.5% envelope) |
| `records_10t`, `records_1t` | 10, 1 | `records.bz2` | 4 | Secondary guardrail (`#3822` 1.5% envelope) |
| `random_10t`, `random_1t` | 10, 1 | `random.bz2` | 4 | Secondary guardrail (`#3822` 1.5% envelope) |

## 3. Pre-Timing & Mechanism Gates

1. **Machine-code parity (Standing Rule `#3820`):** Immediately after compiling the 4 binaries (`{default,jcc32} × {base,cand}`), run [`../asm_check.py`](../asm_check.py) with `"" --require-h2` for `base` and `"R,B,S,M" --require-h2` for `cand`. Every binary must pass and archive `asm-<build>-<arm>.json` plus `asm_check.txt`.
2. **Exactness & malformed parity:** Exact SHA-256 parity across all 7 corpora (`wikidata_x4`, `text`, `runs`, `pattern`, `records`, `random`, `onebyte`) and all malformed fixtures at both 1T and 10T before timing begins.
3. **Unmultiplexed Comet Lake `perf stat` (`wikidata_x4_10t`, both builds, `STAT_REPS=10`):**
   - `PERF_GROUP_1`: `cycles,instructions,branch-misses,L1-dcache-load-misses,l2_rqsts.miss`
   - `PERF_GROUP_2`: `cycles,instructions,l2_rqsts.references,LLC-load-misses`
   - Counters must be enabled `>= 95%` of the window (no multiplexing).

## 4. Frozen Decision Rule

- **`STOP`:** any hard gate failure (exactness/malformed mismatch, `asm_check.py` failure, SHA-256/bytes/blocks mismatch, fallback, non-positive CPU/RSS, missing cell, or `< 6` paired rounds).
- **`HOLD`:** in either build (`default` or `jcc32`), no Wikidata cell improves beyond 95% CI noise (`hi < 1.0`), any Wikidata cell regresses beyond noise (`lo > 1.0`), `primary_tradeoff.assess` returns `owner` (outside `#3822`'s `1.015` small-loss envelope on `text`), any secondary guardrail (`runs`, `pattern`, `records`, `random`) has `gmean > 1.015`, or peak RSS exceeds `1.10x`.
- **`UNEXPLAINED`:** policy passes in both builds, but unmultiplexed `perf stat` fails to confirm the combined mechanism (`instructions <= 0.965`, `cycles <= 0.990`, and at least one of `branch-misses <= 0.995`, `L1-dcache-load-misses <= 0.995`, or `l2_rqsts.miss <= 0.995` in both builds). `LLC-load-misses` is informative (not a hard gate) because `M` raises LLC while `S`+`R` offset it.
- **`PROMOTE`:** policy passes in both builds and mechanism counters confirm in both builds.

**Owner amendment (binding):** `HOLD` stays tied strictly to this frozen confirmation alone. `score.py` additionally reports `unresolved_1p5_cells` (any secondary guardrail cell where half-width `(hi - lo) / 2 > 0.015`, or `lo <= 1.0` and `hi > 1.015`) without changing the verdict logic. If `default/runs_10t` or `default/pattern_10t` still cannot resolve a 1.5% effect from this run, a separate guardrail follow-up (longer samples, its own decision rule, and an alignment check via instruction and branch-miss counts) will be registered before measuring it.
