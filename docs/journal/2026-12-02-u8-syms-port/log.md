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
