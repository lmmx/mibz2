claim: decoder-composition--experimental-ledger-release-audit
by: claude-code
outcome: done
evidence: research/composition-probes/experimental-ledger-release-audit/AUDIT.md; frontier/ledger.tsv

**What was asked:** take each of the 11 `experimental` ledger rows (and the decoder PRs blocked on lineage) to `default` or to an exact handoff, using valid physical evidence only.
**What I found:** Three rows (#1110, #1217, #1312, the four-lane forward walk) were stale. That code has been the default OpenCells walk since #1775, adopted on i9 bundle origin/evidence 22f2d7d6 (wikidata 0.8773x wall at 1T to 0.9132x at 12T). The other eight don't qualify. #1053's only physical run is an i9 STOP. The three mtf-fold rows have VM evidence only. The rest are research instruments that are never meant to run on a production path. The ledger was also missing four shipped defaults (#1343, #1594, #1775, #1783), all before v0.5.23. Of the PRs blocked on lineage, four have live holds and #2398's claim is under an open flag; none is a default candidate.
**What changed:** `frontier/ledger.tsv`: #1110, #1217 and #1312 are now `default`, citing #1775's i9 evidence, and the four missing default rows are added. `ledger.py --check` and `--missing --since v0.5.17` both pass. Audit table and handoffs are in AUDIT.md.
**What's next:** mtf-fold rows → `mtf-fold-streaming-admission`. Its blocking hold (#1940) is released and the PR is closed, so it reopens `blocked → open` at the next free claim slot (12/12 now), starting from `origin/build/mtf-fold-full-f8` @ 16f37aa2. #1053 → #2592 (held, i9 port being supplied); remove or update the stale `a6b-endpoint-redesign` Cargo note when it lands.
**Caveats:** no measurement was spent. The four new rows' figures are copied from their registered merge messages. The edits to effect sentences for #1110/#1217/#1312 only remove the "experimental" wording.
**Incidents:** none
**Utility:** 3 | Release notes and blog cards now see the four-lane walk and four other shipped defaults as default, and the mtf-fold rescue's stale block is identified with its exact reopen condition.
**Enjoyment:** 3. **Strain:** 1.
