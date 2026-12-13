# Research-flow replay: recorded results (append-only)

Each section names the exact inputs and code it was scored with. Reproduce with
`python3 frontier/tools/research_flow.py replay FILE [--since T] --points`.

## 13 December 2026: Stage 1, development and held-out

Code: `frontier/tools/research_flow.py` as committed with this file. Rules: `RULES.md` including its
13 December amendment, both committed before the held-out score below was computed.

### Development: `november.json` (the 29 November journal fixture), since 2026-11-28

An independent Python reproduction of the journal's JavaScript numbers. With the actual gap taken
as the union of recorded run intervals and an older pin superseded by its re-pin, the library
reproduces the journal's `historical-results.json` to three decimal places:

| H | scored | actual mean | one-run MAE | coverage MAE | coverage F1 | one-run F1 | reactive F1 | constant F1 | rule |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 60 | 26 | 33.176 | 13.443 | 11.283 | 0.909 | 0.933 | 0.872 | 0.894 | SHADOW-USEFUL |
| 90 | 26 | 55.766 | 19.915 | 15.355 | 0.957 | 0.917 | 0.850 | 0.917 | SHADOW-USEFUL |

This period was already seen; it is a fixture and a regression test, not evidence.

### Held-out: `december.json`, receipts 2026-12-03 to 2026-12-13T16:00Z, scored once

Inputs: origin/evidence `bd683a3ad3d38e92606a501cdb073828ad0e3fb0`, origin/master
`7171cff14cdaf966d34913c36eef057d60dea691`; 106 receipted runs, 152 queue admissions/withdrawals.
Full per-point output: `december-replay.json`.

| H | points | scored | unknown | actual mean | one-run MAE (bias) | coverage MAE (bias) | coverage F1 | one-run F1 | reactive F1 | constant F1 | rule |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 60 | 104 | 92 | 12 | 36.43 | 15.70 (+12.78) | 12.60 (+5.34) | 0.896 | 0.918 | 0.865 | 0.918 | NOT-DISTINCTIVE |
| 90 | 104 | 92 | 12 | 61.19 | 20.18 (+18.02) | 14.79 (+10.38) | 0.983 | 0.983 | 0.816 | 0.983 | SHADOW-USEFUL |

Reading, within the frozen rules:

- The coverage forecast estimates uncovered minutes better than the running job alone at both
  horizons on held-out data (MAE −20% at H=60, −27% at H=90), and still over-predicts the gap
  (positive bias): supply that arrives after the decision is, correctly, not credited.
- As a binary signal it adds nothing over "always pressure". At H=90 the SHADOW-USEFUL verdict is
  a tie with the constant rule (89 of 92 scored windows had ≥15 uncovered minutes); at H=60 the
  constant rule beats it. The current reactive predicate is the worst signal at both horizons
  (it misses 17 and 27 real gaps), because recorded queue rows exist whose supply runs out within
  the window.
- After a run starts, the workstation is on average uncovered for 36 of the next 60 and 61 of the
  next 90 minutes. Readiness supply, not signalling, is the binding constraint; this agrees with the
  29 November journal and with a predictive controller having little room to beat a constant one.
- 12 of 104 decision points were unknown, all from overlapping attempts (a run starting while
  another had overrun its estimate) or a recipe without returned history. They were not scored.

Consequence: Stage 1 keeps the read-only shadow line in `brief` for prospective readback. On this
evidence a Stage 2 effective-priority projection is **not justified as a signal**: the simpler
constant comparator matches or beats it. What the forecast adds is the minutes estimate and its
named supply, which the shadow shows. A future case for Stage 2 would need prospective readback
showing a decision (which eligible preparation to take) that the constant rule cannot make, and the
two independent adversarial records the claim requires.
