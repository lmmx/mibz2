claim: default-a5a6a-fast-build
by: claude-code
outcome: partial
evidence: master 5beac1cf; V2 6908d990 merged as 698f6532; research/composition-probes/a6a-v2-transfer/README.md; bench/cooperative/bench-a6a-v2-transfer-i9.json

**What was asked:** carry the preserved guarded A6a V2 through PERFORMANCE-POLICY §2c's early
physical screen, which #2405 admitted on 3 December but which stalled behind a take-review that
refused it (the PR's branch base predated its lease base).
**What I did:** integrated #2405 by take-review after an update merge of master (no content
change), then merged V2 onto `5beac1cf` (no conflict; no new `unsafe`; `open::` tests 52 passed)
and registered the screen as two cooperative recipes, Wikidata and text. An independent review of the first head found that one two-corpus plan could never pass `verify_grid` (a single output hash per grid), so the panels are split; it also asked for an explicit INCONCLUSIVE verdict and an RSS flag, both adopted before data. `child.sh` builds `ab` from `git archive` of
the pin and of the baseline identically and runs each build's shipped default decoder through
`ARM@EXE`; the dispatched `ab` is an in-executable A/A. Locally both builds decode text, runs and
pattern identically at 1 and 10 threads. A 12-round local rehearsal on text exercised the whole
path and the scorer (container timing, not evidence).
**Decision rule:** frozen in the README before data: HARM (a primary wall interval wholly above
1) blocks production integration; GAIN or NEUTRAL proceeds through §1–2 and exact-head CI.
**What's next:** independent review of the recipe at its exact head; green CI; queue row on
master; `ready/` tags for both panels at that head; readback by `score.py`; then the
production decision on this same branch.
**Dispatch (02:26Z):** `ready/` for both panels requested at exact head `16bdcc0c` after independent review 6214340558 and CI. Jobs not waited for, both red for reasons outside this diff: `build` (site; `docs/scripts/test_check_prose.py` fails identically on clean master `6a0f3886`, docs/team/CI-INCIDENTS.md) and `check` (a `merged_into` cycle between two other claims on master at the merge ref, fixed by #2665; `frontier.py check` passes on this head and on master). Every other job, including `rust`, `miri`, `fuzz-smoke`, the wheels and the CI `bench`, passed at the head.
**Prior screen, found after dispatch (accounted for here, not in the frozen README):** the 3 December `bench-a6a-v2-screen` (claim `a6a-v2-screen-queue`, delta `2026-12-03-a6a-v2-screen-readback.md`, evidence `7882b591`, sha256 `2d38859a…`) returned VOID. Its frozen validity rule required a finite per-row `throttled_ms`, which was null on all 320 rows because the counter is unavailable under the i9's unlimited cgroup quota. Parity was 40/40. Its descriptive contrasts (ineligible) showed no primary harm (Wikidata 8T 0.924 [0.905, 0.944]). That readback asked that any future screen resolve the unavailable counter prospectively and obtain independent scrutiny. This screen is a separately registered redesign, not a repeat. It runs on the cooperative `ab run` machinery, whose validity is `verify_grid` plus regime equality, including `env.cpu_quota.state`. Its frozen rule makes no use of `throttled_ms`, and it was independently reviewed (6214340558). I should have found the earlier attempt before registering. My evidence search used the claim's term `a5a6a`, and the run was named `a6a-v2`.
**Caveats:** physical wall effect is unknown until the bundle returns; the VM CPU signal is
diagnostic only.
**Incidents:** none
**Utility:** 2 | gives the starved workstation queue a default-path candidate whose screen decides a production merge.
