claim: opt-in-heavy-ci
by: claude-code
outcome: done
evidence: docs/notebook/2026-12-23-opt-in-heavy-ci/README.md ("After"); before.tsv.gz and after.tsv.gz beside it

**What was asked:** compare queue latency before and after heavy CI became opt-in, from Actions timestamps. It was the claim's last condition.

**What I found** (23 December against the first 24 hours after #3955, which had twice the heads and merges):

| | before | after |
|---|---:|---:|
| pull request heads / merges | 126 / 32 | 254 / 68 |
| pull request runner min, per head / per merge | 69 / 273 | 39 / 146 |
| pull request job wait, p50 / p90 (min) | 13.0 / 52.2 | 7.2 / 25.4 |
| `run-signal.yml` wait, p50 / p90 (min) | 0.7 / 19.6 | 1.7 / 22.8 |
| most jobs waiting at once | 345 | 219 |

- **The two queue predictions failed as written.** Both waits were to fall below 5 minutes. The day was not the like-for-like one they assumed, but the signal workflow's p90 did not improve at all.
- **The rule holds.** 81 heads ran light checks alone, and no heavy check ran for a head that had no label.
- **No cache:** 188 of 9,943 pull request minutes repeated a pass that the classifier proves redundant.
- **The runners are the limit.** About 16 jobs run at once when the queue is long, on both days, and GitHub gives the signal no priority.

**Already repaired by others:** a research-only merge could cancel the decoder tests of the merge before it and leave master's Test green (seen at bd5281b7, whose identical tree had passed on its pull request). Since #3967 each master commit finishes its own run.

**Not from this change:** 9 of master's site runs failed because GitHub Pages did not serve the new build within the check's time. The same step failed 5 times on 22 and 23 December.

**What's next:** the signal's delay is still open, and it is not a question of redundant CI. It needs either more concurrent hosted runners, which is the owner's to buy, or a way for the signal not to queue behind them. It is written here for whoever takes it.

**Incidents:** none
