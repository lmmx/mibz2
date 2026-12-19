# big-leap

Investigation record for claim `big-leap` (19 December 2026, branch `research/big-leap`).

Full write-up, `stage-counters-i9` analysis, dead-ends checks, paired-median tables, and i9
confirmation protocol: [docs/journal/2026-12-19-big-leap.md](../../../docs/journal/2026-12-19-big-leap.md).

## Contents

- `run_attempt1.py`: dual-build (`default` + `jcc32`) `examples/ab.rs` paired-median screen of
  `base`, `big-leap-elim`, `big-leap-spell`, `big-leap-settle-1t`, and `big-leap-compose`.
- `results/attempt1/`: raw JSONL outputs and `summary.json` for Attempt 1 (including
  `wikidata_1t_oneshot`).
- `overlap-screen/`: standalone Cargo crate for Attempt 2 (cross-stage two-block overlap of
  Block A's `chase_or_walk` + Block B's T5 `spell`, plus 10-lane and 12-lane scalar chase controls
  across all 233 Open Wikidata blocks in L2-cold cycling).
- `results/attempt2/`: raw 15-round paired-median outputs (`default.txt`, `jcc32.txt`).
- `run_attempt3.py`: dual-build (`default` + `jcc32`) `examples/ab.rs` paired-median screen of
  `base`, `big-leap-wire` (branchless AVX2 `vpmaskmovd` in `src/open/outq_avx2.rs`),
  `big-leap-chase10` (`LANES = 10`), zero-copy `big-leap-settle-1t`, and `big-leap-all`.
- `results/attempt3/`: raw JSONL outputs and `summary.json` for Attempt 3.

## Summary of verdicts

| Attempt | Arm | Verdict | Key VM paired medians (default / jcc32) |
|---|---|---|---|
| 1 | `big-leap-compose` (`elim V6 + spell P6/T5 + settle1t`) | **KEEP** | `wikidata_1t_oneshot`: `0.9566 / 0.9730` (9/9 jcc32); `wikidata_1t`: `0.9648 / 0.9859` |
| 2 | `V1`–`V3` (`chase_A + spell_B` interleaved per step) | **KILL** | `1.1185 / 1.1075` (`V1`), `1.1544 / 1.1414` (`V2`), `1.2486 / 1.2298` (`V3`) |
| 2 | `V4` (`chase_scalar<10>` L2-cold) | **KEEP** | `0.9703 / 0.9724` on combined chase+spell (`~5%` on chase alone; 0 lane-state spills) |
| 2 | `V5` (`chase_scalar<12>` L2-cold) | **KILL** | `1.0101 / 1.0106` (replicates row 180's 12-lane spill cliff) |
| 3 | `big-leap-all` (`elim + spell + settle1t_zc + wire + chase10`) | **KEEP** | `wikidata_1t`: `0.9599 / 0.9514` (9/9 both); `wikidata_1t_oneshot`: `0.9573 / 0.9695` (9/9 both); `wikidata_x4_4t_stream`: `0.9530 / 0.9511` (`0.9441` CPU, 7/7 jcc32); `text_x4_1t`: `0.9977 / 0.9929` |
