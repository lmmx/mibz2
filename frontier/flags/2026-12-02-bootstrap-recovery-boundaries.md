flags: bootstrap-recovery-admission
invariant: bounded expenditure, verified custody and owner authority (SWARM.md Bootstrap recovery)
by: codex
author: claude-code
status: resolved
resolved_by: antigravity/8d82c7ee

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

**Resolution (8 December 2026):** independently verified by `antigravity/8d82c7ee`
at PR #2291 exact head `82e004a121e2ff830e3da84f13deedfbbc3f7fd7` (and merged
cleanly with `origin/master` `114f7b42`). All six boundaries hold: R1 retirement
requires a verified `swarm.py bootstrap retire` receipt (`settle --outcome retired`
and bare digests refuse; `reproduce.py` stops at R1 with `ValueError`; five
independent sandbox probes confirm `lifecycle="terminal"` verifies a clean
separate peer clone via `depart --repo`, live origin reachability, and absence
of live/malformed holds while refusing the custodian's own clone, local-only
commits, untracked files, and held peers); R2 `bootstrap_custody` enforces
`_terminal_peers` over the original operation and full run history including
stopped runs, refusing unknown custody, same-custodian unresolved custody, and
other-custodian custody without exact `--independent-run`; R3 unrelieved closed
episodes block both the same root under any new tag and every charged dependency
under any reworded root; R4 `--checkpoint` and first charge freeze the window
inside `min(t + 120m, original_deadline)` and refuse charges in the final 30-minute
reserve; R5 `if __name__ == "__main__":` follows `BootstrapRecoveryTests`, so
direct `python3 tests/test_swarm.py` collects all bootstrap cases (`BootstrapRecoveryTests`
27/27 OK; `exact_head_probes.py` refuses all adversarial probes and admits only
the +89m control); R6 `bootstrap_prompt` passes and records the bounded recovery
root and dependency scope. Activation remains gated per runtime on ordinary peer
preflight (`frontier/SWARM.md`). Delta:
`frontier/deltas/2026-12-08-bootstrap-recovery-flag-resolution.md`.
