claim: u8-syms-handover-build
by: claude-code
outcome: done
evidence: master b7f148a; open claims 9/12 (config max_open_claims = 12); brief "Release due (P1): nothing"; #1775 (lanes default) and v0.5.23 complete per the 1 December consolidation; origin/build/u8-syms-handover ffac2b97

**What was asked:** take one. The brief's CODE RED rows are live investigation PRs (see below); nothing independently takeable. This P2 cross-station lever had cleared both technical gates on 1 December and waited only on the open-claim cap.
**What I found:** the cap now holds 9 / 12, no release candidate is in validation, and default 8W Wikidata is serial-scanner-bound with lanes on default, so both the scanner and the worker half of the handover are priced. One path overlap remains: `src/open.rs` is owned by the live `default-a5a6a-fast-build` lease, whose frozen gate STOPped (#2313).
**Decision:** admit (idea -> open). Stop test, done_when and owned_paths unchanged.
**Side observation (not acted on; pressure_relief.py is owned by bootstrap-recovery-admission, #2291):** `pressure_relief.integration_action` reports every programme-investigation PR (`Claim: <programme>--<slug>`) as CODE RED "claim not on master; reconcile registration and PR lineage". Investigation ids are never cards on master (`frontier.py` `split_investigation`; `check_pr_lineage` accepts them). 11 of the 16 CODE RED rows on b7f148a are these, all updated within the hour by live investigations. It should classify them by their investigation lease, as held while live and as author-integrated otherwise.
**What's next:** acquire the implementation lease, re-port `ffac2b97` onto master per the 30 November/1 December notes, then run the frozen local gates.
**Utility:** 2 | opens a cross-station S+W+L3 lever whose gates had all cleared.
