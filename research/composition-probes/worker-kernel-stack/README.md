# Worker-Side Kernel Stack on `10t_par_fused` (`bench-worker-kernel-stack-i9`)

Investigations: `decoder-composition--worker-kernel-stack`, `hot-loop-chain-spelling-production`.  
Full analysis, predictions vs VM results, and B5 audit: [`docs/journal/2026-12-19-worker-kernel-stack.md`](../../../docs/journal/2026-12-19-worker-kernel-stack.md).

## Feature Matrix (all opt-in; default build unchanged)

| Arm | Cargo `--features` | Mechanism |
|---|---|---|
| `pf_base` | `par-fused` | Confirmed `10t_par_fused` baseline (`109.08 ms`, `7.69 GB/s`, PR `#3762`) |
| `pf_v6b` | `par-fused,elim-v6b` | Priority 1: `V6b` register-chain elimination + direct link-word stores (`#3747`/`#3764`, B5 ACCEPTED `#3741`) |
| `pf_p6` | `par-fused,spell-inline-long` | Priority 3: `P6`/`PB6` 1× in-loop `LONG` + AVX2 `bl64` + `.p2align 6` inside `spell_settle` (`T5` dropped) |
| `pf_v6b_p6` | `par-fused,elim-v6b,spell-inline-long` | Priority 1 + 3 composite |
| `pf_r7a` | `par-fused,wire-branchless` | Rank 7a: `span <= 16` two-`vpmaskmovd` + 16-wide AVX2 wiring (`wire_fwd_edges` `Ir -59.8%`, `Bcm -39.2%`) |
| `pf_r7b` | `par-fused,chase-wide-const-bits` | Rank 7b: const-`BITS` (`17`/`18`) 12-lane spill-free scalar chase |
| `pf_stack` | `par-fused,worker-kernel-stack` | Combined stack (`elim-v6b` + `spell-inline-long` + `wire-branchless` + `chase-wide-const-bits`) |

Dropped arms:
- **Priority 2 (`pass1` `out.resize` zero-fill removal):** Dropped without repeating PR `#3501` (`1.006×` i9) / Neon `R2-A4` / `#3678`; direct Callgrind census inside `10t_par_fused` on full `wikidata.bz2` measures `construct_capped` `out.resize` at `0.06% Ir` (`1.76M / 2,822.6M`) because `POOLED_FROM = 64 KiB` preserves hot `~900 KiB` lengths.
- **Rank 4b (`spell-literal-prefix`):** Retained as a standalone opt-in diagnostic feature, excluded from `worker-kernel-stack` after both `LLP16` (15-cycle serial chain) and `SWAR4` (`+156k` mispredicts at `0.816^4 = 44.3%` entropy) regressed VM wall/CPU vs `spell-inline-long`.
- **`T5`:** Dropped per owner amendment and `bench-v6-in-context-i9` (`#3764`).

## Frozen i9 Decision Rule (`i9/score.py`)

For each arm vs `pf_base` on physical i9-10900K Wikidata ×4 (`10t_par_fused`, 10T unpinned, 12 rotated rounds × 2 builds):
- **KEEP:** `10t_par_fused` paired wall geometric mean 95% t-CI wholly `< 1.000` in both `default` and `jcc32`, `text_1t` guard 95% t-CI lower bound `<= 1.005` in both builds, peak RSS `<= 1.05×`, and 100% SHA-256 parity.
- **HOLD:** point estimate `< 1.000` in both builds without clearing 95% CI, or placement-only `text_1t` shift.
- **STOP:** point estimate `>= 1.000` in either build or real Open regression.

## Files

- `i9/prediction.json` — frozen pre-measurement `plan.py` predictions (and measured `109.08 ms`-anchored targets)
- `i9/harness/worker_stack_bench.rs` — unmodified public-API benchmark driver (`10t_par_fused`, `10t_par_fused_inmem`, `1t_fused`, `1t_oneshot`, `read_only`)
- `i9/run.sh` — combined physical i9 driver (`just submit bench-worker-kernel-stack-i9`, `expect=30m`)
- `i9/score.py` — automated readback & frozen decision scorer
- `i9/validate.py` — CI dry-run validator (`just validate-bench-worker-kernel-stack-i9`)
- `bench_par_fused.py`, `build_and_bench.py`, `check_malformed.py`, `results/` — VM ablation, exactness, and malformed-parity artifacts
