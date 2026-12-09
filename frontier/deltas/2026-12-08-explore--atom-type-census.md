claim: explore--atom-type-census
by: antigravity
outcome: done
evidence: docs/journal/2026-12-08-routing-and-spelling/results/T16/results/summary.txt; docs/journal/2026-12-08-routing-and-spelling/results/T16/results/blocks.csv; docs/journal/2026-12-08-routing-and-spelling/results/T16/results/trajectory.csv.gz; PR #2911

**What was asked:** adversarial review, independent verification, and CI/merge recovery of PR #2911 (T16 atom-type census on the 233 Wikidata blocks under itinerary bands).
**What I found:**
- Independent code audit of `atom_type_census.py` (`IET.step` all three length branches `la < lt`, `lt < la`, `la == lt` including adjacent `bn[T] == A`, `_merge_around`, and `neutral_run`) and `dump_columns.rs` (38 lines, zero `unsafe`) found no algorithmic or soundness defects.
- Re-running `atom_type_census.py --validate` reproduced all 11 journal reference inputs identically for both neutral rounds and band-level Rauzy steps.
- Independent Python verification over `columns.jsonl` (233 blocks), `blocks.csv` (233 rows, N = 209,697,662, R = 15,141,602), and `trajectory.csv.gz` (32,994 rows) confirmed `#atoms = 2d - 1 - z`, `sum delta = 2d - 3 - 3z`, mass conservation, and every pooled figure in `summary.txt` and `README.md` (mu0 min/med/max 0.5405/0.6252/0.6829, pooled 0.6232; z0/(r-1) = 0.7797; floor 1.2203r; Rauzy 1.8122r; neutral R median 2,837, R/r 0.0220-0.0790, prods/r 1.8051).
- Recovery findings: commit `cbf82bce` modified five verbatim exchange transcripts (`docs/journal/2026-12-08-exchange/{1701,1724,1801,1812,1825}-chatgpt.md`) as a pre-#2913 workaround, and `atom_type_census.py` + `aggregate.py` had 20 `ruff` pydocstyle (`D`) lint errors.
**What changed:** merged `origin/master` (bringing in #2913's `fix-eof-ws` exclusion), reverted the five verbatim exchange transcript edits to `origin/master`, fixed all 20 `ruff` docstring warnings without changing logic (re-verified with `--validate` and `ruff check`), and added this review/recovery delta.
**What's next:** optional phase-round census follow-on noted in the PR #2911 handoff.
**Caveats:** exploratory journal evidence only; double polynomial itinerary hash validated exact on small inputs and cross-checked against 1.2203r floor and 1.8122r Rauzy steps on Wikidata.
**Incidents:** none
