claim: coop-frontier-integration
by: claude-code
outcome: done
evidence: frontier/tools/frontier.py, bench/run_requests.py, frontier/tools/experiment_lifecycle.py, frontier/tools/research_conditions.py, tests/test_frontier.py (TestCooperativeLifecycleIntegration), bench/test_run_requests.py (Investigation, ExactHeadEquivalence), bench/cooperative/LIFECYCLE.md section 6

**What was asked:** make the frontier consume the cooperative lifecycle: investigation-owned run requests, the exact-head CI equivalence, receipts-first evidence and supply, the five replenishment cases, purpose-based disposition, circulation of physical findings, and concise loop text.
**What I found:** queue supply and `pin_has_evidence` read archives only and pooled every SHA in a bundle, so a `base` pin matched as a candidate and a partial batch bundle would count as evidence. The failed ColumnDirect attempt counted as outstanding supply. Run requests required a queue-owning claim and the external pre-commit status even when the exact-head all-files check had passed. A diagnostic PASS always pointed to C6 adoption.
**What changed:** receipts are read first through `experiment_lifecycle.evidence_state`; archives are a final-only, role-aware fallback. A recovery-required, superseded or malformed attempt is *consumed*: listed apart as neither supply nor occupied capacity. A new queue state, `cooperative`, means only started cooperative attempts are pending; it attracts at most one short experiment. An investigation lease may request a ready signal for its own registered plan, within its receipt-charged budget, under every other existing check. `check_ci` uses `ci_checks.effective_status`. Returned results name their registered purpose and investigation, and only transfer confirmation or unregistered history points to C6. Findings that cite `receipts/<attempt>/` circulate with that provenance; a batch receipt alone stays partial.
**What's next:** the acceptance claim cooperative-rd-lifecycle: a hermetic end-to-end test, then the physical demonstration on the workstation.
**Review (O2, one round, a different agent, at 46a3e4b8: request changes):**
- (1) The investigation ceiling failed open: NaN, Infinity or 1e308 was accepted, an omitted ceiling skipped the check, and a later plan could raise it.
- (2) Malformed, negative or non-finite batch effort was charged as zero or negative spend. A non-numeric effort aborted the whole reconcile pass.
- (3) A flag naming the programme did not hold its investigations.
- (4) A new test was flaky: it read a stale request's decision.
- (5) A malformed `completeness.json` read as absence, and therefore as supply.
- Minor: an A/A bundle's head counted only as a base. The replenishment note promised a duration it does not check.

The review confirmed the lease binding, the plan read at the exact reviewed head, the investigation-id checks and the exact-head pre-commit equivalence.

**Resolution (all accepted):**
- Registration refuses non-finite budgets and caps the investigation ceiling.
- An investigation request needs a ceiling, and that ceiling must equal the one its first attempt recorded.
- Spend for authority is strict (`investigation_spend(strict=True)`). Unreadable starts of the recipe refuse, and lifecycle errors become refusals.
- Programme flags match.
- The test selects its decision by ref.
- A malformed or contradictory `completeness.json` raises, so the queue reads unknown.
- A/A heads stay candidates, and the note is reworded.
- Regression tests cover each item.

**Caveats:** live `frontier.py workstation` now reads ColumnDirect as recovery-required rather than outstanding. No physical run.
**Incidents:** none
