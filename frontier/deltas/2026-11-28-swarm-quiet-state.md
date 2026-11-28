claim: swarm-quiet-state
by: claude-code
outcome: done
evidence: PR #1400; tests/test_swarm.py RestStateTests (4) and swarm tests; tests/test_frontier.py 92 pass (one updated: cap 0 is now drain, still refused)

**What was asked:** the three rest states (drain, closing, quiet) as states the tools sense, failing closed.
**What I found:** each part of the frozen stop test now holds in hermetic tests. Cap 0 in limits.toml is accepted as drain: `claim`, continuation `resume` and flux admission refuse with a drain message, `brief` says DRAIN; renew and take-review of finished work still work (finish what you hold). Every checkpoint fetches master before reading the state; an unfetchable master is quiet. The independent review found the first version read a stale local origin/master in renew and verify, which the tests hid by fetching first; fixed, with a test that does not fetch. A `quiet_at` ahead (in `swarm.toml`, beside the other swarm settings rather than in limits.toml, whose single-key strictness the admission client relies on) shows minutes left and clips claim and renew expiry. A passed or unreadable `quiet_at`, or unreadable limits, is quiet: claim, renew, verify, take-review and resume refuse; release, mark, yield-review and finish-review work in every state. Legacy clients reject 0 as invalid, so they refuse too.
**What changed:** frontier.py `rest_state()`, `clip_to_quiet()`; config() accepts 0 from limits.toml only; continuation.py resume; README limits paragraph and the rupture row; SWARM.md "Going quiet".
**Review:** independent cold review (a separate agent, read-only, ran both suites and its own probes): changes required at 4342b60 (stale origin/master in renew, verify and flux charge; drain ignored by flux; consolidation holds passing verify; five lesser findings), all fixed; approve at 075f0ff. It judged quiet_at a narrowing, not a RULES D matter.
**Caveats:** quiet is sensed at checkpoints; a participant between checkpoints learns of it at its next one, as in asoc-autom. No time-of-check/time-of-use guarantee between `verify` and a merge.
**Incidents:** none
**Utility:** 2 | a swarm-wide stop that is a state, not an error message, and reaches already-working participants.
