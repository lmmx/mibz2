# One matched i9 comparison: H81 + LB64 vs H81 vs stock (AOT)

Registration: [`bench/cooperative/bench-combined-h81-lb64-i9.json`](../../../../bench/cooperative/bench-combined-h81-lb64-i9.json)
Base commit: `a60552acc7deef25c68515f50932acc87cb3634f` (master, includes `#4027`).
**Review and validation only. No workstation queue row is added and no i9 signal is sent.**

## Question

On fresh Wikidata ×4 `decode_parallel` at 10 unpinned threads on the i9-10900K (against the 125.77 ms 0.5.38 reference and 83.88 ms target), how much real wall time do:
1. **Combined `H81 + LB64`** save over matched **`stock_aot`**?
2. **Incremental `LB64`** save over matched **`h81_aot`** (separating whether LB64 survives real hardware overlap in both D and J)?
3. **Incremental `H81`** save over matched **`stock_aot`**?

## Matched arms (6 binaries, all compiled with rustc 1.99.1)

Every arm exports immutable `a60552acc7deef25c68515f50932acc87cb3634f`, applies its SHA-256-verified patch, and compiles `examples/ab` with **identical** `-C target-feature=+avx2,+pclmulqdq,+sse4.1,+ssse3` and `safe_arch = "=0.7.4"`:

| Arm | Patch | Layout |
|---|---|---|
| `stock-aot-D` | `safe-arch-lock.patch` | default (`D`) |
| `h81-aot-D` | `h81-4027-aot.patch` | default (`D`) |
| `comb-aot-D` | `combined-h81-lb64.patch` | default (`D`) |
| `stock-aot-J` | `safe-arch-lock.patch` | JCC32 (`J`) |
| `h81-aot-J` | `h81-4027-aot.patch` | JCC32 (`J`) |
| `comb-aot-J` | `combined-h81-lb64.patch` | JCC32 (`J`) |

`J` adds `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.
Only compare arms sharing the same static target-feature flags and layout. Production shipment of LB64 would require a separate runtime-dispatch change and independent B5 review of any `unsafe` dispatch wrapper.

## Frozen forecast (measured combined costs; NOT summed)

From the archived 0.5.38 i9 comparison (`#4101`), reference Wikidata ×4 10t median is **125.7675 ms** and paired log-ratio dispersion is **sd = 2.49%**.
Measured single-worker Callgrind full-worker `U` savings (from [`../results/summary.tsv`](../results/summary.tsv)):
- `comb-aot` / `stock-aot` on `wiki`: **−5.099% D, −4.660% J** (mean −4.88%)
- `h81-aot` / `stock-aot` on `wiki`: **−3.424% D, −3.415% J** (mean −3.42%)
- `comb-aot` / `h81-aot` on `wiki`: **−1.734% D, −1.289% J** (mean −1.51%)
- `comb-aot` / `h81-aot` on `h06` (distinct c06): **+0.589% D, +0.534% J** (only 4/136 blocks fit 512-slot buckets)

Assuming **60%** (50%–70% range) of the full-worker `U` saving translates to unpinned 10-thread wall time after serial scanning, teardown, and thread overlap:
- **`comb-aot` / `stock-aot` (`wiki-x4`, 10t):** point **0.9707** (~**3.68 ms saved**, **122.09 ms**); interval **0.955–0.990** (D: 0.9694, J: 0.9720).
- **`h81-aot` / `stock-aot` (`wiki-x4`, 10t):** point **0.9795** (~**2.58 ms saved**, **123.19 ms**); interval **0.968–0.993**.
- **`comb-aot` / `h81-aot` (`wiki-x4`, 10t):** point **0.9909** (~**1.14 ms saved**); interval **0.980–1.005**.

## Power and batch plan

With paired log-ratio `sd = 2.49%` (`alpha = 0.05` two-sided, 80% power):
- Resolving −2.93% needs `n = 7` pairs; resolving a conservative −1.50% needs `n = 22` pairs.
- Plan: **3 batches × 32 paired rounds = 96 paired rounds per layout (192 pooled pairs)**, 1 discarded warmup per batch, `batch_seconds = 1800`, `budget_seconds = 4800`.
- Expected 95% CI half-width: **±0.50% (±0.63 ms)** per layout, **±0.35% (±0.44 ms)** pooled — enough to resolve `comb-aot / stock-aot`, `h81-aot / stock-aot`, and even a ~1% incremental LB64 gain!

## Frozen decision rule

One attempt. Keep all 96 paired rounds per layout; no retries, no dropping rounds, no re-running on noise.
1. Require a complete verified grid, matching output SHA-256 (`838,800,784` bytes on ×4), and median peak RSS ratio ≤ 1.05 (`comb-aot` / `stock-aot`).
2. **ADMIT `combined` (`H81 + LB64`) for runtime-dispatch & adoption study** if:
   - `comb-aot / stock-aot` geometric mean < 1 in **both** `D` and `J` AND pooled upper 95% CI < 1; **AND**
   - `comb-aot / h81-aot` geometric mean < 1 in **both** `D` and `J` AND pooled upper 95% CI < 1; **AND**
   - no secondary guard (`wiki-x1`, `text`, `random`) loses more than 5% (PERFORMANCE-POLICY §2 rule 3).
3. **ADMIT `H81` alone (drop LB64)** if `h81-aot / stock-aot` clears rule 2's ratio checks in both `D` and `J` while `comb-aot / h81-aot` does not (or if `h06`/distinct regression is judged unacceptable after runtime dispatch).
4. **STOP** otherwise. Either way, record the `h06` (distinct c06) ratio explicitly so the 512-slot bucket overflow risk is tracked.

## Relation to #4097, #4100, and #4101

All three existing PRs are left unchanged:
- `#4097` tests W1 alone (superseded here by full H81 ported past `#4027`).
- `#4100` tests S + stage ledger (S lost to W1 4/4 cells and cannot stack with H81; dropped here).
- `#4101` tests FIUW8 alone (superseded here by LB64 composed on top of H81, with matched `h81-aot` in the same run).
