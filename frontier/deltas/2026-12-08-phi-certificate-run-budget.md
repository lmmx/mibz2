claim: permutation-constructor-golf--phi-certificate-run-budget
by: claude-code
outcome: done
evidence: frontier/atlas/constructors/2026-12-08-phi-certificate-run-budget.md; research/permutation-constructor-probes/phi-certificate-run-budget/INVESTIGATION.md; research/permutation-constructor-probes/phi-certificate-run-budget/data/SHA256SUMS
verdict: STOP (scoped dead end)

**What was asked:** take one, preferring constructor golf on the atlas's best return maps. Lead 0 bars a new constructor variant without a paper pre-screen, so I took the open question the phi-copy-spelling receipt left: is there a source of run-start SA samples (the Φ certificate) cheap enough for chain-seeded acquisition to undercut `OpenCells`?
**What I found:** the certificate may cost at most `c* = V/r − 1 − |I|/r` per sample before anything still uncharged. On held-out Wikidata that is 0.424 in aggregate and at most 0.759 on any block; 0/116 blocks admit one operation per sample, and the best known exact source (Cells' weight-only Rauzy–Veech induction) pays 1.68–1.87. The underlying fact generalises: `OpenCells` makes only 1.71–1.98 visits per BWT `L`-run on every measured corpus, so an acquisition that pays two unit operations per run is at or above the whole decode almost everywhere.
**Validation:** hash-checked inputs; row-by-row join asserted (equal `n`, `r`; `N_pred = r` on 116/116); totals reproduce the published pins (`V` 13,525,480, `r` 7,508,693, `|I|` 0.0271 `n`).
**What changed:** a small standalone script, record, raw per-block table, constructor receipt and a dead-ends row. No `src/`, root `Cargo.*`, queue or catalogue edit.
**What's next:** nothing on this route unless someone proposes a run-start sample source that needs no dependent step per sample. For any new constructor, state operations per `L`-run against 1.7–2.0 first.
**Caveats:** counts, not time. The aggregate figure was computed once in exploration before the record existed; the script recomputes everything from pinned inputs.
**Incidents:** none
**Utility:** 2 | Closes the open term of the chain-seeded acquisition line without spending a build, and gives the programme a one-number pre-screen (visits per L-run) for future constructors.
