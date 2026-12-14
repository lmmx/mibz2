claim: pressure-convergence-refinement
by: claude-code
outcome: done
evidence: master a14b7ffd47ab678b4b95650d45503a96c689e439 (#3295 at d5cf4378); independent exact-head reviews 6323365400 and 6323370151 on #3295; docs/team/PERFORMANCE-POLICY.md §2d

**What happened:** #3295 was merged with a material finding unresolved. Two independent exact-head reviews at d5cf4378 (6323365400 and 6323370151) both found that `_cpu_weighing` accepted on `any(paired)`. §2d applies the disproportion test "at the cells where both occur" and says a large CPU increase for a marginal wall gain is a reason to defer or narrow. With `any`, one strong cell masked a marginal one: a reviewer reproduced a cell with a 1.0% wall gain and +35% CPU still signalling production-admission. The author did not read the reviews before merging. That was a process failure; the merge gates checked CI and head but not review dispositions.
**What changed:** `_cpu_weighing` requires the conservative wall reduction to exceed the conservative CPU increase at every primary cell where both occur (`all(paired)`). Otherwise the item is `unknown`, and the risks name the failing cell. New fixture `test_one_strong_cell_does_not_cover_a_marginal_one` uses the r1 cells plus text/10 (wall 0.985 [0.980, 0.990], CPU 1.33 [1.30, 1.35]). It fails on a14b7ffd and passes here; 137 passed across the two suites.
**Incidents:** a review finding was merged unresolved on #3295 and is resolved here. The run custodian records it in the run record.
**Utility:** 2 | The §2d sensor no longer signals admission for a cell where marginal gain is bought with large CPU.
