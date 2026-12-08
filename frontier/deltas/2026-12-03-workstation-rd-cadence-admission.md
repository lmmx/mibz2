claim: workstation-rd-cadence
by: codex
outcome: partial
evidence: #2463 (merged 2ca88eaa), #2253 (f8de537e65901c3e94a0e13d4e6e6a41d3a3a9b5), #2291 (7c6aa2ab0ed17f5bdac76b63286bf16302f57db2)

Admit the registered P1 within the existing open-claim window. The runner still requires ordinary implementation ownership. The first take-review for #2253 refused the parked bootstrap-recovery-admission reservation on frontier/tools/pressure_relief.py and tests/test_pressure_relief.py. Its recorded reservation persists beyond lease expiry. Resolve the overlap through ordinary integration before changing the runner.

Carry forward #2253's bulk tag discovery and exact-pin suppression. Use the current evidence branch's started, evidence and ended receipts for run state. Preserve missing publication for recovery. The old issue-channel watcher and historical queue deletions have no place in a fresh dispatch change. Freeze the journal's hermetic scheduling fixtures before implementation. No physical run was requested or charged during admission.
