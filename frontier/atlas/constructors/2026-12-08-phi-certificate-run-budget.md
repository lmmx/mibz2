# Φ-certificate per-sample budget: under one operation per run start on every held-out block

**Kind:** paper pre-screen (derived-BWT lead 0) over pinned published counts; nothing timed; no
catalogue row. **Investigation:** `permutation-constructor-golf--phi-certificate-run-budget`
(mechanism `run-start-sample-budget`). Record:
[`INVESTIGATION.md`](../../../research/permutation-constructor-probes/phi-certificate-run-budget/INVESTIGATION.md);
script `budget.py`; manifest `data/SHA256SUMS`. Inputs: the phi-copy census (`4b741c98…e0dc`)
and the open-residual run-floor census (`e7663a47…3e56`), joined row by row (116/116 equal `n`,
`r`; `N_pred = r` on every block).

## Result

Takes the open question of [`2026-12-07-phi-copy-spelling.md`](../products/2026-12-07-phi-copy-spelling.md):
a source of run-start SA samples cheaper than 1.68 `r` steps.

Chain-seeded acquisition with Φ-copy spelling undercuts `OpenCells`' whole decode only if the
certificate costs `c < c* = V/r − 1 − |I|/r` per sample, with every uncharged term (copied-letter
resolution, ranking, move build, toehold, consumer) still to come out of `c*`.

| held-out Wikidata | value |
|---|---:|
| `OpenCells` visits per `L`-run, `V / r` | 1.801 |
| aggregate `c*` | **0.424** |
| per-block `c*` min / median / max | −0.058 / 0.445 / 0.759 |
| blocks admitting `c = 1` | **0/116** |
| best known exact source (Cells / weight-only Rauzy–Veech) | 1.68–1.87 |

**Reusable pre-screen.** `OpenCells` makes 1.71–1.98 visits per BWT `L`-run in aggregate on every
measured corpus (held-out 1.80, train 1.71, docs_md 1.76, src_rs 1.98, repo_json 1.78). An
acquisition paying two unit operations per `L`-run is at or above `OpenCells`' total on every
corpus, on 94/116 held-out and 108/117 train blocks and every dense block. State operations per
`L`-run on paper before building a constructor.

## Disposition

Route closed (scoped dead end) for every known exact certificate source. It reopens only for a
sample source below about 0.42 operations per run start (0.76 on the best block) that also
accounts for the uncharged terms. Counts, not time; see the record's caveats.
