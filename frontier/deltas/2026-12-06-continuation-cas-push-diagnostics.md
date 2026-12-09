claim: continuation-cas-push-diagnostics
by: claude-code
outcome: done
evidence: PR #2526 (frozen tests c9426ef7, fix 063888fe); tests/test_continuation.py TestPushDiagnostics (6 tests; 50 passed)

**What was asked:** stop `continuation.py` reporting non-CAS `git push` failures as `already exists`, keeping CAS refusal semantics and fail-closed behaviour.
**What I found:** on git 2.43 a force-with-lease mismatch, including "ref must be absent" when it exists, prints the porcelain line `!<TAB><src>:<ref><TAB>[rejected] (stale info)`. A rejecting pre-receive hook prints `[remote rejected] (pre-receive hook declined)` plus `remote:` stderr. An unreachable remote prints no status line and exits 128. The old code mapped all three to one CAS-loss result.
**What changed:** `GitRefStore.cas` keeps push stdout/stderr. Only the exact-ref lease rejection returns `(False, None)`. Every other non-zero push raises `ContinuationPushError(ContinuationError)` with `sanitise_push_diagnostic` output: one line, at most 600 characters, URL userinfo and ANSI/control characters stripped. The message says the remote outcome is uncertain and nothing was retried. Callers' CAS-loss paths (`declare` duplicate, `watch`/`resume`/`done` races) are unchanged; a non-CAS failure now propagates as a refusal instead of being retried as contention or reported as a lost race. The card moves to `done` here. Admission from `idea` to `open` must merge first (see the companion defer delta).
**What's next:** nothing required. The 1 December incident's underlying cause stays unknown; this does not reinterpret it.
**Caveats:** classification relies on git's porcelain wording `[rejected] (stale info)`; any other wording fails closed as an explicit error, never as a silent CAS loss. Pushes that succeed remotely but report failure (dropped connection) are reported as uncertain, not resolved.
**Incidents:** none
**Utility:** 2 | Continuation publication failures now carry their actual cause, so the next masked-hook or transport failure becomes an actionable incident rather than a hunt for a nonexistent ref.
