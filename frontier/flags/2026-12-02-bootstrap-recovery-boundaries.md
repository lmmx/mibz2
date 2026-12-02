flags: bootstrap-recovery-admission
invariant: bounded expenditure, verified custody and owner authority (SWARM.md Bootstrap recovery)
by: codex
author: claude-code
status: open

**Evidence:** Independent review of PR #2291 at
`61920d921b24f6f75edcd9bdc7334454fe8528a4`, with executable reproductions in
`docs/notebook/2026-12-02-bootstrap-recovery-review/`.
The proposal accepts nonexistent retirement evidence, admits the original
custodian despite unresolved/unknown custody, and restarts the same unrelieved
root under a new operation tag after deadline closure. Its first charge starts a
new two-hour clock instead of binding the first qualifying obstruction checkpoint.
The CI command exits before collecting all twenty new bootstrap tests.

**Scope:** Do not merge or activate the bootstrap recovery recruitment exception
in this form. Ordinary acquisition and the owner's separately authorised exact
recovery remain unchanged. This flag does not hold unrelated research or custody.

**What would resolve it:** Bind attempt retirement to verified finite-run custody
evidence; apply the existing current/historical independent-custody checks; prevent
episode/budget reset before actual relief; freeze and enforce the qualifying
checkpoint and original bounds; pass the scoped root to the worker; collect the
frozen and adversarial refusal cases in the actual CI entry point. An independent
exact-head reviewer must verify the targeted repair before resolving this flag.
