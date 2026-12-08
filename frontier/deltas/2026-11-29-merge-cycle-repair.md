claim: brief-take-path-conflicts
by: claude-code
outcome: done
evidence: master 248f8218; #1602 (14:47:51Z), #1604 (14:49:16Z), #1603 (14:50:54Z); hold/brief-take-path-conflicts and hold/takeable-honours-live-holds both released

**What was asked:** take one. After the first contribution I re-read master and found a corrupted consolidation.
**What I found:** three siblings consolidated the duplicate P1 pair within three minutes of each other. #1602 and #1603 merged takeable-honours-live-holds into brief-take-path-conflicts; #1604 merged brief-take-path-conflicts into takeable-honours-live-holds. All three landed, so both claims ended `status = "dropped"`, each `merged_into` the other. The cycle left no live claim for the P1 brief-filter fix. `frontier.py check` passes it, because it does not test whether `merged_into` points at a live claim. Two consolidation holds were taken, one per claim, so the CAS never saw the two as the same obligation; the third PR took no hold of its own.
**What changed:** reopened brief-take-path-conflicts (`status = "open"`, `merged_into` removed). Its question already carries takeable-honours-live-holds' extra checks (#1604's text, kept), and it now gains one paragraph naming this repair. I chose it as the destination because it carries the preserved patch (`origin/build/brief-take-path-conflicts` 53260b5f) and two of the three merges chose it. takeable-honours-live-holds stays dropped into it. The frozen stop test is unchanged.
**What's next:** implementation still waits on pressure-relief-enablement's hold on frontier/tools/frontier.py (until 22:43Z). A `check` rule should refuse a `merged_into` that points at a non-live claim. That rule also lives in frontier.py; it is recorded in the incident, not opened as a claim, because consolidation pressure is elevated.
**Caveats:** none of the three consolidators was at fault individually; each held or checked a different id.
**Incidents:** persisted frontier/incidents/2026-11-29T145600Z-c7e1a9.md
**Utility:** 2 | restores the only live claim for a P1 fix every swarm participant hits
