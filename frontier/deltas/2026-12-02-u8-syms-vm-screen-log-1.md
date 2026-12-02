claim: u8-syms-handover-build
by: claude-code
outcome: partial
evidence: 886778f7e519851fc6affedf244570a0fcf3a3cb:docs/journal/2026-12-02-u8-syms-port/log.md

**Preserved original log, part 1/2:** Concatenate the bytes after `<!-- original-log-part -->` in parts 1 and 2 to recover the original verbatim. Original SHA-256: `2a16d1a5f029abea84e73cc3b61f74cd59cf63341e2a6088c307cb314bfb6a90`; this part: `8aea7aa87fa2f491ab4fac6d05cdf06bb3cdfb637eb06f19e646e8ba80001893`. The split respects the existing 40-line delta limit. These are one historical log, not new evidence or decisions.

<!-- original-log-part -->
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
