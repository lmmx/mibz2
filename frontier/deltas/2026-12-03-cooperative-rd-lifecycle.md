claim: coop-lifecycle-evidence
by: claude-code
outcome: partial
evidence: bench/cooperative/LIFECYCLE.md, frontier/tools/experiment_lifecycle.py, tests/test_experiment_lifecycle.py (20 tests)

**What was asked:** implement the cooperative experimental lifecycle migration from the five assessments; first a shared contract and four work packages.
**What I found:** the assessments converge on one missing shared meaning: investigation, experiment, attempt and batch identities and their lifecycle. Every consumer (receipts, continuation, replenishment, runner, submission) re-derives readiness from archives and assumes one terminal run.
**What changed:** the contract (bench/cooperative/LIFECYCLE.md) and its executable semantics (experiment_lifecycle.py: registration validation, interpret, continuation mapping, role-aware evidence matching, completeness, four clocks, investigation spend, purpose disposition); receipt.sh accepts batch-NNNN and suspended events; CI runs the new tests. Claims: coop-lifecycle-evidence and coop-scientific-execution open; coop-responsive-scheduling, coop-frontier-integration and the acceptance cooperative-rd-lifecycle at idea within max_open_claims (10 open + 2). Owner direction recorded in decisions.md.
**What's next:** take a package; admit the idea packages as slots free. No consumer uses the module yet, so behaviour is unchanged until the packages land.
**Caveats:** no runner, receipt reader, continuation or frontier behaviour changed in this contribution; no physical run.
**Incidents:** none
