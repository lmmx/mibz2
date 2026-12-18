claim: release-0-5-29
by: claude-code
outcome: partial
evidence: origin/evidence ae178649 release-preflight/20261215T120824Z.tar.gz sha256 4b1a3161596397e5dd4d49aed97d4d04544abc1f2c70874648e45da914912ff7; recalibrate-0529/run-20261215T124412Z.tar.gz sha256 dcfeebe6ee2d1aa955dc9140974c3ae1c9c75b5cce5e90840414ab2824f8a811
verdict: valid-pass

**§3.5 preflight receipt for the 0.5.29 candidate `dc53aebf`** (readback of the VALID PASS in `2026-12-15-release-0-5-29-preflight-pass.md`; this delta carries the fields `release_preflight.py verify` parses).

- `preflight_candidate`: `dc53aebfd981c2c07d96fb811ad77a069a687d8f`
- `preflight_base`: `233673b9a921fdf589c1304f24b2674f936a2fc5`
- `preflight_evidence_commit`: `ae17864980f5e1f8ccb23080c4f1ee3a19a19359`
- `preflight_bundle`: `release-preflight/20261215T120824Z.tar.gz`
- `preflight_sha256`: `4b1a3161596397e5dd4d49aed97d4d04544abc1f2c70874648e45da914912ff7`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `dc53aebfd981c2c07d96fb811ad77a069a687d8f`
- `preflight_recalibration_evidence`: `b30763d6 recalibrate-0529/run-20261215T124412Z.tar.gz (sha256 dcfeebe6ee2d1aa955dc9140974c3ae1c9c75b5cce5e90840414ab2824f8a811; recipe bench/recalibrate-0529 c5d05102, decoder pin dc53aebf); no adoption in any family, trims unchanged`

**§5c recalibration verdict (repaired sweep, 12:44Z–13:47Z, exit 0, digest verified against its sidecar).** All three families are valid (no VOID): pinned 14 cells, unpinned 25, dispatch 4; every one NOT ADOPTED (Holm does not reject), so no retune ships and the shipped trims stand. The first run (`recalibrate-0529/run-20261215T110558Z`) is VOID and kept as evidence only.

**Dispatch family, a finding to carry.** The shipped in-memory dispatch (`mibz2-inmem`, pool from ten unpinned) against the forced stream path (`mibz2-mem`): stream over shipped, wall ratio on Wikidata ×4 1.0658 [1.0513, 1.0805] at 10 threads, 1.1028 at 12, 1.0977 at 16, 1.0810 at 20 (pool faster by 6–10%); on text 0.9487 [0.9045, 0.9950], 0.9230, 0.9414, 0.9278 (stream faster by 5–8%, memory 1.13–1.14); random mixed. The frozen scorer verdict is NOT ADOPTED at every count, so the dispatch ships as merged, unchanged by 0.5.29 (`pool_workers` is untouched). The registration's prose consequence ("stream faster on a primary corpus: the dispatch does not ship at that count") would read the text cells the other way. That is reported to the owner as an ambiguity, with the recommendation to ship as merged: the dispatch has shipped since 0.5.27, it wins the principal workload, and the text difference is a reported trade-off, not a 0.5.29 regression.
