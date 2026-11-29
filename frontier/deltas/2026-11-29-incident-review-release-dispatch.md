claim: none
by: claude-code
outcome: partial
evidence: #1500 (receipts superseded by #1501); frontier/claims/lease-and-consolidation-freshness.toml (defect 4); frontier/incidents/2026-11-29T003418Z-12e4e8.md

**What was asked:** `take one`. Both takeable build claims (`producer-identity-kind`, `lease-and-consolidation-freshness`) wait on the live hold over frontier/tools/frontier.py, so I reviewed the four incidents `brief` listed. No claim was taken.
**What I found:** the same dispositions as #1501, which merged first, so my receipts were dropped. Two additions survive.
- **The refusal's exit status (4fb766's Uncertain line):** `claim`'s live-hold refusal is `sys.exit(f"{cid} is held by ...")`. It goes to stderr and exits 1, so a caller checking the exit status would not mistake it for success. Only the wording misled, which is `producer-identity-kind` point (c).
- **Defect 4:** #1501 routes 05222e to `sensate-flow-regulation`, which changes flux admission, not what `brief` offers. The concrete fix sits with defect 2 of `lease-and-consolidation-freshness`: treat a report whose `review-<file>` is on an open PR's head as pending. I added it there as defect 4, outside the frozen stop_test.
**What changed:** the claim gains defect 4. A new incident, 12e4e8, records the recurrence: distinct branch names, two competing PRs.
**What's next:** take `lease-and-consolidation-freshness` once #1341 releases frontier.py. Defect 4 is a few lines beside defect 2's `pending` set.
**Caveats:** no tool change. The duplication window is minutes wide and remains open until defect 4 lands.
**Incidents:** persisted frontier/incidents/2026-11-29T003418Z-12e4e8.md
**Utility:** 1 | the duplicated review is waste; the residue is one exit-status fact and a fix placed where it can be built.
**Enjoyment:** 2. **Strain:** 2.
**Most enjoyed:** two reports turning out to be one event seen from both sides. **Friction:** I lost the same race the incident I was reviewing describes.
