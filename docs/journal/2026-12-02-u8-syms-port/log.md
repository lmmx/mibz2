# u8-syms-handover re-port: investigation log (append-only)

Claim: `u8-syms-handover-build` (consolidation lease, session 5399a107856c; admission waits on max_open_claims).
Code: branch `build/u8-syms-handover-v2`, base master `b7f148a`. Re-port of `ffac2b97` with the scanner's
duplicated compact decoder replaced by a `SymSink` trait over master's `Patches::flush`.

## Screen 1 (frozen before data, 2 Dec ~17:05Z): VM exploration, not i9 evidence
- Machine: 4-vCPU Intel Xeon @ 2.10 GHz cloud VM, 48 KiB L1d/core, unpinned noise expected.
- Input: corpora/wikidata.bz2 (SHA-256 per bench/wikidata.json, 431 blocks, 209,700,196 B out).
- Arms: master `b7f148a` vs branch head, both `cargo build --release` default features; `ab` harness,
  output hashes compared every run.
- Measure: `ab run --threads 1,4 --rounds 12`; `station_balance` scanner S and worker W at 1T.
- Rule: continue to the full local gate set if wikidata 1T wall median ratio <= 0.99 and scanner S
  <= 0.97 with no 4T regression > 1.01; otherwise inspect codegen (vzeroupper, shlx/shrx counts in
  decode_runs_bmi2) once, then STOP with a scoped note if still short.
- Budget: <= 30 min VM wall for this screen.

## Screen 1 result (2 Dec ~17:40Z): STOP on the frozen rule
Code `facd5b80` (branch) vs `b7f148a` (master); `ab` bench 12 rounds, default settle, `--max-busy 3`,
same bytes on every run. Raw: scratchpad only (VM exploration, not retained as evidence).

| cell | branch/master wall [95% CI] | CPU ratio | peak RSS |
|---|---|---|---|
| wikidata 1T | 1.026 [0.948, 1.110] | 1.020 | 27 / 27 MB |
| wikidata 4T | 1.048 [1.007, 1.091] | 1.044 | 82 / 84 MB |

4T per-thread CPU medians: workers 0.555 vs 0.505 s, `mibz2-scan` 0.05 vs 0.05 s; branch runs saw
higher co-tenant load (others_busy 0.16 vs 0.06, steal up to 3.3%).

Inspection pass (the one allowed): `decode_runs_bmi2` codegen is unchanged in kind (0 `vzeroupper`,
60 `shlx`/`shrx` both; 3219 vs 3369 instructions). perf at 1T, 3 runs per arm, samples at 4999 Hz:

| function | master | branch |
|---|---|---|
| total | 2963 / 3058 / 3236 | 3168 / 3021 / 3457 |
| `decode_runs_bmi2` (S) | 230 / 241 / 235 | 233 / 233 / 256 |
| runs front (`front_avx2` / `front_avx2_u8`) | 208 / 220 / 205 | 213 / 211 / 228 |
| `induce_cells` (untouched) | 769 / 752 / 828 | 804 / 783 / 989 |

**Reading:** the two functions the handover touches are flat within run-to-run noise. The scanner's
part of the original prototype gain (`-7.45..-7.78%` A3, measured before #1343) was largely captured by
#1343, which already stages a `u8` chunk and widens only at its per-chunk flush; the residual is the
flush's 2-byte store, too small to see here. The `u8` runs front shows no paid gain on this
(AVX-512-class, 48 KiB L1d) VM. The 4T wall regression is within co-tenant noise but is not a gain.
Peak RSS falls ~2 MB at 4T, consistent with the handover's halved buffers and the only effect seen.

**Verdict (exploration, VM scope):** STOP. No measured S or W gain at 1T/4T; the remaining value is
the memory clause alone. Not i9 evidence: the claim's frozen i9 stop test was not run.
