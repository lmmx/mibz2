claim: lane-walk-text-regression-repair
by: codex
outcome: partial
evidence: Benchmark run 46462303211, job 142001555309, artifact 15398788178 (result.json, comment.md, open-route-summary.md); exact head c0e9725a41b21c9982ea11db3c4758e169eb370b against base 88178376434fea67bcdb08db1eecc4f73f2ed1f6

**What was asked:** Read the paired CI benchmark of the newly pinned 0.5.23 candidate against v0.5.22.
**What I found:** AMD EPYC 9V74, four virtual CPUs on two physical cores, Rust 1.99.1, ten paired rounds and matching bytes. The forced lazy route (1T) measured text wall 1.000 [0.992, 1.008] and Wikidata 0.928 [0.916, 0.940]. The earlier 1T text observation was on a Xeon 8573C and a different candidate.
**Default path:** Text wall change at 1T was −2.7% [−7.1%, +1.8%], at 2T −0.0% [−3.1%, +3.2%], at 4T +0.8% [−2.6%, +4.2%]. Wikidata best-to-best wall was −1.0% [−2.1%, +0.1%]. The resource assessment detected no change on its four measures. Secondary wall regressions were pattern at 1T (+1.6% [+0.2%, +3.1%]) and random at 2T (+2.7% [+1.0%, +4.4%]).
**What's next:** The release remains blocked on physical recalibration and the subsequent full preflight against v0.5.22. Neither CI placement measured the i9 text cell at 10T.
**Incidents:** persisted frontier/incidents/2026-11-30T164731Z-44cc0d.md
