# Ledger (append-only)

One line per decision: round, mechanism id, stage reached, verdict, the number that decided it, and
where its record is. Rejected candidates keep only the minimum reproducible evidence.

| when (UTC) | round | id | stage | verdict | deciding number | record |
|---|---|---|---|---|---|---|
| 2026-12-24 15:20 | F | captures | foundation | built | 16 blocks; x1 counts exact vs production | [captures/](captures/) |
| 2026-12-24T16:24Z | R01 | W00 | seed panel | complete | 3 lenses, 16 picks, every pick p <= 0.05; v1 wave loop stopped after the seeds and superseded by the asynchronous climb (wf_d53eccb1-306), whose feed watcher ingests W00 | synth/W00/ |
