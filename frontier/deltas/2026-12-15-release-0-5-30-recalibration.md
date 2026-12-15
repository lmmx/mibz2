claim: release-0-5-30
by: codex
outcome: partial
evidence: [sweep](https://github.com/lmmx/mibz2/blob/ce2096fac7c039e97e294f0e78b10fe2bb24abb3/recalibrate-0530/run-20261215T182735Z.tar.gz), [registration](https://github.com/lmmx/mibz2/blob/18c723ab8106e3478d1587a441a515800dce45ee/docs/journal/2026-12-15-recalibration-0530-registration.md), #3483 #3504

# Keep the shipped plan after §5c

The i9-10900K attempt 20261215T182730Z-18c723ab8106 ended with exit 0
at 19:30:32Z. The receipt, sidecar and recomputed SHA-256 agree at
22b351ed66ca022545181886f1d9324e86e11d2d79d133702e596fe03f1071a2.
The bundle records runner 18c723ab8106e3478d1587a441a515800dce45ee.
Its src, Cargo.toml, Cargo.lock and .github/ci_scope.py match the
accepted 932299414300129270dc412b9320aa1b31fc213a exactly.

I replayed the three frozen two_arm.py calls at the runner commit.
All verdict files reproduced byte for byte. Twelve paired rounds,
Wikidata ×4 with text and random guards, Holm α 0.025 per family.

- Pinned 4, 6, 8 and 10 threads, 648 rows. All 14 NOT ADOPTED.
- Unpinned 4, 6, 8, 10, 12, 16 and 20, 1,152 rows. All 25 NOT ADOPTED.
- In memory versus forced streaming, unpinned 10, 12, 16 and 20,
  288 rows. All four NOT ADOPTED. Forced streaming improves text
  wall (0.911–0.941) but raises its memory 13.2–15.0% and slows
  Wikidata ×4 (1.085–1.095). Keep the dispatch as registered.

The pre-data prediction of no adoption held. No MONODROMY prediction
was made. All four optional DRAM counter attempts failed to count.
The frozen verdicts stand. No retune or new adoption.

Next run the existing twelve-round §3.5 gate once at the accepted
candidate against py-0.5.29, peeled 13b237d20a709695efcf6a3af989b752d162aa4a.
Publication remains blocked pending the separate verified result.
