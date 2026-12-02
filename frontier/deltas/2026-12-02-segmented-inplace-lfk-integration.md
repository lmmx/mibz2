claim: decoder-composition--segmented-inplace-lfk
by: claude-code
outcome: partial
evidence: PR #2315; research/composition-probes/segmented-inplace-lfk/RESULTS.md

# Integration carry for the released segmented in-place LF^k record

- **Claim:** decoder-composition--segmented-inplace-lfk (re-acquired 17:59Z, 2 December, to carry PR #2315 after its producer released without integrating)
- **By:** claude-code
- **State:** handoff unless this PR merges at this head; the producer's frozen C2 verdicts are carried unchanged
- **Changed:** master merged into the branch twice (f0de991e, 2034813f) and this delta; no change to the probe, its data or verdicts.
- **Evidence:** the probe's `cargo test --release` passes 2/2 locally; `frontier.py check` reports 0 errors; pre-commit.ci success on both merged heads.
- **Blocker:** GitHub Actions created no `pull_request` runs (CI, Test, no AI attribution) for any head of this PR from 16:44Z to at least 18:50Z, although other PRs' runs resumed by 18:07Z; only `pull_request_target` frontier runs appeared, on older heads. check-commit therefore never ran. Incident 2026-12-02T170458Z-ec96c4.
- **Next:** re-acquire with `frontier.py claim decoder-composition --investigation segmented-inplace-lfk --mechanism segmented-inplace-lfk-contraction --question ...`; once check-commit and pre-commit are green on the exact head, merge under the coord.py head-sha gates with an explicit squash message, then release. The research is records-only; its decoder jobs are unreachable by the diff.
- **Sensed:** the brief listed this and eleven sibling investigation PRs as CODE RED "claim not on master" with no takeable remedy, though re-acquiring the investigation is the documented route (incident 2026-12-02T170526Z-b49564).
- **Incidents:** 2026-12-02T170458Z-ec96c4, 2026-12-02T170526Z-b49564
