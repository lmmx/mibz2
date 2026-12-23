claim: decoder-composition--factorial-stack-composition
by: factorial-stack-composition
outcome: partial
evidence: bench-factorial-stack-i9/20261221T043430Z-b9ea8b2033bc-batch-0000.tar.gz at 06818dfc900e27994bee9be05e44e02262dbca9a, SHA-256 fb3948a6dbbfafcbb5604bc8f73e671f522cb4cc38e771ee7c642ee4544cc3a9, attempt bench-factorial-stack-i9/20261221T043430Z-b9ea8b2033bc, pin b9ea8b2033bc618044b1076fa0706d73ed959e46 (#3847)

**Exploratory diagnosis from partial batch 0 only — NOT an acceptance verdict.** Batch 0 overran its 1,800 s `batch_seconds` allowance (`effort_seconds = 3,857.6 s`, 64.3 min, `overran = true`, `exit = 3`), capturing all 32 arms × 7 files × 2 thread counts × 2 rounds = 896 exact samples (zero hash or fallback errors).

## 1. Root-Cause Breakdown of the 97.1% Batch-0 Overhead (3,857.6 s vs 111.1 s timed decode)

- **Quiet-machine gate misfire (~2,688 s / ~70%):** `examples/ab.rs:4120-4130` computes `others_s = ((b1 - b0)/HZ - cpu).max(0.0)` over the child process's full lifetime (`span`), and under `--unpinned` puts all unaccounted CPU into `unseen_s`. `BusyWindow::judge` (`examples/ab.rs:2893`) triggers a 2.0 s `GATE_SAMPLE_S` sleep whenever `unseen_s / span > 0.50` or `busy > max_busy (1.5)`. Because `i9/clock.rs` reported `cpu = cpu_seconds() - c0` (excluding the entire warm+verify pass and all `child.sh` shell CPU), the gate fired on every invocation (`1,344 × 2.0 s = 2,688 s`).
- **Per-sample `child.sh` startup overhead (~430–500 s / ~12%):** On every `child` call, `i9/child.sh` spawned `rustc -vV` (~308 ms VM), `sha256sum` on 47.4 MB `wikidata-x4.bz2` (~433 ms VM), `git rev-parse × 2`, `sha256sum` on scripts/binary, `ab cores-list 1`, and `getconf`, wasting time and adding unreported CPU to `others_busy`.
- **Redundant `wikidata-x4` 1T cell (~163 s) + single-threaded SipHash `DefaultHasher` (~43 s):** `wikidata-x4` at 1T alone averaged `847.3 ms/arm` (49% of all decode time), and `DefaultHasher` verified 839 MB single-threaded (~450 ms per warm pass).
- **One-time Batch-0 builds + `#3820` `asm_check.py` (~320–350 s / ~8%):** Shared profile build cost incurred once in Batch 0 only.
- Accounted total: `2,688 + 430 + 333 (warm+timed decode) + 350 (builds+asm) + 5 (settle) ≈ 3,806 s` vs measured `3,857.6 s` (~98.7%).

## 2. Exploratory Main Effects (Log Wall, 16 Arms ON vs 16 OFF, 2 Rounds)

Diagnosis only — two rounds do not resolve small effects:

- **Wikidata ×4 10T** (`rep_sd`: `1.39% D / 0.90% J`, 95% half-width from 16-arm OLS residual `df=9`: `1.40% D / 0.76% J`):
  - `R` (`retained-ranks`): **`-2.76% D / -2.06% J`** (note: owner readout `±1.5%` D/J)
  - **`X` (`spell-xmm8`): `+3.20% D / +3.47% J`** — clear loss in both builds (`+4.47% D / +4.00% J` on Wikidata ×1 1T, `+3.76% D / +3.85% J` on ×4 1T, `+3.18% D / +2.66% J` on ×1 10T)
  - `B` (`atlas-elim-bm8`): `-0.25% D / -0.89% J` (within noise at 2 rounds)
  - `S` (`atlas-settle-v6`): `+0.38% D / -0.77% J` (within noise at 2 rounds)
  - `M` (`atlas-magic-avx2`): `-0.07% D / -0.40% J` (within noise at 2 rounds on ×4 10T; `-2.68% D / -1.91% J` on Wikidata ×1 1T, `-2.09% D / -1.98% J` on text 1T)
  - `P` (`elim-pair33`): `-0.07% D / +1.08% J` (within noise at 2 rounds)
- **Top exploratory 2FIs (`wikidata-x4` 10T):** `BP=RS` (`H33` same-loop merge) `-0.85% D / -0.66% J`; `RM=BX` `-1.43% D / +0.19% J`.

## 3. Next Action (`bench-factorial-v5-i9`)

Drop `X` (`spell-xmm8`) and re-run as the clean overhead-fixed 5-factor Resolution-V design `2^(5-1)_V` (`I = -R·B·S·M·P`) over `{R, B, S, M, P}` (`research/composition-probes/factorial-stack-composition/v5/`), with:
1. Full process `RUSAGE_SELF` reported as `"cpu"` (plus decode-only `"timed_cpu"`) so `ab run`'s quiet-machine gate tracks actual child CPU (`gate.kind == "window"`).
2. Zero-subprocess `child` fast path in `v5/child.sh` (sources pre-validated `target/factorial-v5-ready/<arm>.env` and `exec`s directly).
3. Fast 4-lane multiply-rotate 64-bit `Hash` matching `examples/ab.rs` (replacing SipHash).
4. Canonical single-corpus `wikidata.bz2` (`reps=4` at 10T, `reps=1` at 1T; eliminates redundant `wikidata-x4` 1T and `wikidata` 10T).
5. **16 global interleaved rounds** (`4 batches × 4 rounds`, `batch_seconds: 1800`) to resolve ~1% effects cleanly (expected 95% half-width `±0.37% D / ±0.24% J` for main effects and all 10 unaliased 2FIs).
