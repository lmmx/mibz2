claim: decoder-composition--factorial-stack-composition
by: factorial-stack-composition
outcome: done
evidence: factorial-sstar-guardrail-followup-i9/run-20261221T132440Z.tar.gz at 5a251ddfbf3c8f7f546195da1253b36be1820e55, SHA-256 52f6330416f41ac641f6a0dd890036aeab5a35f1adbb9594363ce8093ea1de9a, attempt bench-factorial-sstar-guardrail-followup-i9/20261221T132435Z-b83e00db8c09, pin b83e00db8c0937c793e8818ab1a417b0d9ac9e53 (#3859)

**Verdict: `RESOLVED_PASS` (`exit 0`, 2m 45s, `13:24:35Z -> 13:27:20Z`).** Hard gates: `hard_failures = []`, `unresolved = []`, `rss_breaches = []`, `jcc32_breaches = []`, `default_only_alignment = []`, `default_real_regressions = []`; `36/36` exactness + malformed `OK`; `4/4` Standing Rule `#3820` `asm_check.py` `OK` (`avx512_regs = 0`, `align_nops`: `default` `4231`/`4249`, `jcc32` `8465`/`8529`); `28/28` Comet Lake `perf stat` counters `100.0%` enabled (zero multiplexing).

## 1. High-Precision Guardrail Results (`ROUNDS=30`, Matching `x8` Streams)
- **`default:runs_10t` (`inner_reps=32`):** `1.7371 -> 1.7279 ms`, **`0.98933 [0.97955, 0.99921]`** (`hw = 0.0098`, RSS `0.9778`) — **-1.07% faster beyond 95% CI**. Counters: `instr 0.9811`, `cycles 0.9813`, `br-miss 0.9512`, `L1d 0.9946`, `l2_miss 1.0180`, `l2_refs 0.9991`, `LLC 0.6912`.
- **`jcc32:runs_10t` (`inner_reps=32`):** `1.6968 -> 1.6810 ms`, **`0.98991 [0.98215, 0.99773]`** (`hw = 0.0078`, RSS `0.9277`) — **-1.01% faster beyond 95% CI**. Counters: `instr 0.9828`, `cycles 1.0128`, `br-miss 0.9807`, `L1d 1.0004`, `l2_miss 1.0399`, `l2_refs 1.0047`, `LLC 0.7799`.
- **`default:pattern_10t` (`inner_reps=4`):** `25.5200 -> 25.2251 ms`, **`0.99721 [0.98987, 1.00460]`** (`hw = 0.0074`, RSS `1.0093`). Counters: `instr 0.9884`, `cycles 0.9866`, `br-miss 0.9754`, `L1d 0.9843`, `l2_miss 0.9835`, `l2_refs 1.0076`, `LLC 1.0047`.
- **`jcc32:pattern_10t` (`inner_reps=4`):** `24.8462 -> 24.9624 ms`, **`0.99979 [0.98718, 1.01256]`** (`hw = 0.0127`, RSS `0.9905`). Counters: `instr 1.0192`, `cycles 1.0037`, `br-miss 1.0097`, `L1d 1.0183`, `l2_miss 1.0150`, `l2_refs 1.0047`, `LLC 0.9820`.

## 2. Interpretation & Standing Status
The frozen confirmation `bench-factorial-sstar-confirm-i9` (`2026-12-21-factorial-sstar-confirm-readback.md`) retains its append-only **`HOLD`** verdict untouched per the owner amendment. With longer timed windows on matching `x8` streams, both flagged guardrail cells resolve strictly below `#3822`'s `1.015` envelope in both builds — `runs_10t` is faster beyond 95% CI in both builds, and `pattern_10t` is neutral with upper CIs `1.0046 D / 1.0126 J`. Together with the confirmed Wikidata primary gains (`-4.58% D / -3.73% J` ×4 10T; `-4.67% D / -5.60% J` ×1 1T) and unmultiplexed Comet Lake mechanism counters from `bench-factorial-sstar-confirm-i9`, all 12 cells across both builds are faster or neutral.

## 3. Owner Decision (`needs_louis`)
Accept `bench-factorial-sstar-confirm-i9` (`HOLD`) + `bench-factorial-sstar-guardrail-followup-i9` (`RESOLVED_PASS`) and authorise promoting `S* = arm15_RBSM` (`retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2`; `P`/`F`/`X` excluded) as default on `worker-kernel-stack`. **Recommendation: ACCEPT & PROMOTE.**
