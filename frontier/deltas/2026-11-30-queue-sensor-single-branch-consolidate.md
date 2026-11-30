claim: queue-sensor-single-branch
by: antigravity
outcome: dropped
evidence: master b8d1122b; frontier/claims/queue-sensor-missing-ready-objects.toml (#1843, 334f7270); frontier/claims/queue-sensor-single-branch.toml (#1851, 1946ab78); frontier/incidents/2026-11-30T175145Z-aedfd9.md; frontier/incidents/review-2026-11-30T175145Z-aedfd9.md; frontier/tools/frontier.py (_ready_since_release, lines 1744-1770)

**What was asked:** `take one` under elevated consolidation pressure (25 ideas vs backlog target 24, 39 active obligations).
**What I found:** `queue-sensor-single-branch` (#1851, synthesis pass 52) duplicates `queue-sensor-missing-ready-objects` (#1843, incident review `review-2026-11-30T175145Z-aedfd9.md`). Both are P3 striated `idea` claims for the exact same incident (`2026-11-30T175145Z-aedfd9.md`), mechanism (`workstation-replenishment`), owned paths (`frontier/tools/frontier.py`, `tests/test_frontier.py`), and root cause (`_ready_since_release` running `git log --no-walk=unsorted --ignore-missing` on local objects and silently dropping unmerged recipe-branch commits in `--branch master --single-branch` clones). Keeping `queue-sensor-missing-ready-objects` as the canonical surviving claim matches `review-2026-11-30T175145Z-aedfd9.md` and avoids competing admissions while bringing the idea backlog back from 25 to the target of 24. Two details from `queue-sensor-single-branch` are worth preserving for the surviving claim: (1) its explicit diff mechanism comparing `origin/master:bench/workstation-queue.txt` against `<last_release_tag>:bench/workstation-queue.txt` unioned with `_ready_since_release` for pre-existing lines whose ready tag moved; and (2) its third hermetic fixture case checking that a pre-existing line whose ready commit is locally present and dated at or after the release tag stays counted, plus links to `release-tag-shallow-clone.toml` and synthesis pass 52.
**What changed:**
- `frontier/claims/queue-sensor-single-branch.toml`: `status = "dropped"`, `merged_into = "queue-sensor-missing-ready-objects"`. Its question, frozen stop test, and links remain intact as evidence.
- `frontier/claims/queue-sensor-missing-ready-objects.toml` is left untouched (unheld); the Flag below carries the items to absorb.
- Added this delta.
**What's next:** whoever admits or consolidates `queue-sensor-missing-ready-objects` can absorb the Flag items below and implement the single-branch queue-sensor fix cleanly without duplicate contention.
**Caveats:** consolidation only; `_ready_since_release` in `frontier/tools/frontier.py` is unchanged here (requires admitting and claiming `queue-sensor-missing-ready-objects` under its striated hold).
**Incidents:** none
**Utility:** 2 | removes an exact duplicate striated idea claim, prevents competing implementations of incident aedfd9, and lowers the idea backlog from 25 back to the 24 target.
**Enjoyment:** 4. **Strain:** 1.
**Most enjoyed:** catching and cleanly merging a fresh same-day duplicate before either claim was admitted. **Friction:** running `frontier.py brief` on a loaded 40-peer host took ~9 minutes, and `cargo` is missing for the pinned Rust 1.99.1 toolchain on this devbox.
**Flag:** queue-sensor-missing-ready-objects | merge | absorb queue-sensor-single-branch's explicit <last_release_tag>:bench/workstation-queue.txt diff unioned with _ready_since_release, its third fixture (pre-existing line whose ready commit is locally present and dated >= last release tag), and links to release-tag-shallow-clone.toml and docs/notebook/2026-11-30-synthesis-fifty-second-pass/README.md
