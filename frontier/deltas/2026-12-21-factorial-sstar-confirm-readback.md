claim: decoder-composition--factorial-stack-composition
by: factorial-stack-composition
outcome: done
evidence: factorial-sstar-confirm-i9/run-20261221T115748Z.tar.gz at c648034a181682e9c1e6f428f68624d301d1a727, SHA-256 8bc200ac0a12e3fc444d81cf197812a645bb3e95dfcbe3a3ed3ecccb00fdaedb, attempt bench-factorial-sstar-confirm-i9/20261221T115743Z-626b89497a9d, pin 626b89497a9ddd0ba483cbdf2667c746affa39ec (#3857)

**Frozen verdict: `HOLD` (strictly tied to this frozen confirmation alone; `exit 0`, 7m 50s, `11:57:43Z -> 12:05:33Z`).** Zero hard-gate failures: `52/52` exactness + malformed `OK`, `4/4` Standing Rule `#3820` `asm_check.py` `OK` (`avx512_regs = 0`, `align_nops`: `default` `4230`/`4241`, `jcc32` `8438`/`8500`).

## 1. Primary Wins & Unmultiplexed Comet Lake `perf stat` (`100.0%` Enabled)
- **`default` (`policy_pass=False`, `mechanism_confirmed=True`):** `wikidata_x4_10t` **`103.06 -> 99.13 ms`, `0.9542 [0.9225, 0.9870]`** (`-4.58%`, RSS `0.9861`); `wikidata_x1_1t` **`209.05 -> 199.34 ms`, `0.9533 [0.9391, 0.9677]`** (RSS `1.0000`). Counters: `instructions 0.9188`, `cycles 0.9665`, `branch-misses 0.9703`, `L1-dcache-load-misses 0.9758`, `l2_rqsts.references 0.9752`, `l2_rqsts.miss 1.0184`, `LLC-load-misses 1.3266`.
- **`jcc32` (`policy_pass=True`, `mechanism_confirmed=True`):** `wikidata_x4_10t` **`103.64 -> 99.59 ms`, `0.9627 [0.9434, 0.9823]`** (`-3.73%`, RSS `0.9991`); `wikidata_x1_1t` **`213.00 -> 201.70 ms`, `0.9440 [0.9351, 0.9531]`** (RSS `1.0000`). Counters: `instructions 0.9139`, `cycles 0.9543`, `branch-misses 0.9592`, `L1-dcache-load-misses 0.9757`, `l2_rqsts.miss 0.9590`, `l2_rqsts.references 0.9724`, `LLC-load-misses 1.2696`.

## 2. Guardrail Breach Triggering `HOLD` & Unresolved 1.5% Cells
- **Only policy failure:** `default:runs_10t` **`2.0001 -> 2.0363 ms`, `1.01555 [0.98656, 1.04539]` (`hw = 0.0294`)** — `0.00055` above `#3822`'s `1.015` envelope, CI half-width nearly 2× wider than 1.5%.
- `default:pattern_10t`: `26.2683 -> 26.3396 ms`, `1.00011 [0.97995, 1.02068]` (`hw = 0.0204`, centered at `1.00`, unresolved at 1.5%).
- `jcc32:runs_10t`: `2.0065 -> 2.0432 ms`, `1.00924 [0.99309, 1.02565]` (`hw = 0.0163`, PASS `< 1.015`, unresolved at 1.5%).
- `jcc32:pattern_10t`: `26.6393 -> 26.7226 ms`, `1.01286 [0.99615, 1.02986]` (`hw = 0.0169`, PASS `< 1.015`, unresolved at 1.5%).
- All other 8 cells (`text`, `records`, `random`, `runs_1t`, `pattern_1t`) are `<= 1.00` in both builds (`text_10t` `0.9909 D / 0.9878 J`, `text_1t` `0.9859 D / 0.9696 J`, `records_10t` `0.9787 D / 0.9857 J`, `records_1t` `0.9578 D / 0.9810 J`, `random_10t` `0.9784 D / 0.9782 J`, `random_1t` `0.9599 D / 0.9739 J`, `runs_1t` `0.9969 D / 0.9908 J`, `pattern_1t` `0.9901 D / 0.9967 J`).

## 3. Next Action
Keep this frozen `HOLD` intact. Register and run the separate high-precision guardrail follow-up **`bench-factorial-sstar-guardrail-followup-i9`** (`research/composition-probes/factorial-stack-composition/guardrail_followup/`) with longer inner-rep samples (`runs_10t` `file_mult=8, inner_reps=32`, `pattern_10t` `file_mult=8, inner_reps=4`, `ROUNDS=30`) and unmultiplexed Comet Lake `perf stat` (`instructions` + `branch-misses` alignment check) on BOTH `default` and `jcc32` before deciding promotion vs fix.
