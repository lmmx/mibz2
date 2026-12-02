claim: regulatory-demand-projection
by: claude-code
outcome: done
evidence: PR #2215 exact head ba260eeef8111a4bc9f94274cb0a9e6d6f01462c, squash ddf4386763dfaca952cfcadcee74dfb161df1b3c; head-sha passed before and after (--merged); live `swarm.py regulate --arrivals 0 --headroom 10` on master ddf43867

**What was asked:** fresh independent review of the follow-up fix ac01d235..ba260eee (protected gate file frontier/tools/swarm.py), after the first reviewer yielded; then integrate #2215 and satisfy done_when.
**What I found:** the fix is correct and complete. The projection emits four action kinds (`integration:`, `claim:`, `consolidate:`, `admit:`; pressure_relief.py:94/253/280/296). `claim --consolidate` passes the same `reservation_limit()` budget check as an ordinary claim (frontier.py, before `conflicts`), so all three non-integration kinds must count against free holds; `take-review` transfers an existing reservation. `type(...) is int` also rejects bools. 364 swarm, pressure-relief and frontier tests pass at the exact head; merge-tree against master was clean. CI was green except macos (macos-15, x86_64), which was cancelled before any project step, and frontier `mirror`, an optional issue-mirror job cancelled by its shared concurrency group. Neither holds a merge.
**What changed:** #2215 squash-merged at its exact head with an explicit title and message. On master, live `regulate` lists 15 regulatory demand claims with their declared or inferred functions at 11/12 open claims, 13 eligible actions with exact acquisition commands, 6 obstructions with named causes, and the supply bound (min of 13, 40, 13 and native headroom 10). Claim set to done; integration reservation released.
**What's next:** one demand claim (take-review-records-only-consolidation) is still `inferred`, so it should declare `regulates`. PRs #2042 and #1816 declare no claim and appear as author-integrated blockers. Neither was touched here.
**Caveats:** the recovery sensor in `brief` reported `unknown (ValueError)` once this session because master moved during its ~15 s observation ("master snapshot moved"). A rerun was clean. This is fail-closed behaviour under a busy swarm, not a defect here; pressure-convergence-refinement holds that area.
**Incidents:** none
**Utility:** 2 | integrated the regulatory demand projection, so regulatory admission now sees its real demand.
