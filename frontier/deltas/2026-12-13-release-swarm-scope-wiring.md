claim: release-swarm-scope
by: claude-code
outcome: partial
evidence: wiring branch frontier/release-swarm-wiring; `python3 tests/test_release_scope.py` 14 passed; live `swarm.py release --arrivals 0 --headroom 2 --can shell,repo-write`

**What was asked:** the remaining wiring in this claim after the reviewed projection (#3223): a launcher command, CI coverage and the SWARM.md qualification, so `release swarm` is usable (owner direction, 13 December 2026).
**What changed:** `swarm.py release [--arrivals N] [--headroom N] [--can a,b]` forwards its flags to `release_scope.main` and returns its status; nothing is re-implemented in `swarm.py`. `tests/test_release_scope.py` joins frontier.yml's regression suites, with two new tests: the command forwards exactly its flags, and unknown arrivals refuse before any state is sensed. SWARM.md's Release swarm section now names the command, says a launch is at most its printed bound and never on a refusal, that peers told `take one within release` choose only among its listed actions, and that a release whose only leaf is its own claim admits one peer (the serial path). The serial fallback remains for an unavailable or refusing command.
**Live check:** with release-0-5-24-a6a held by its owner (packaging PR #3252), the command lists one obstructed root and prints `launch nobody`.
**What's next:** independent exact-head review of this wiring (it changes admission text and adds a launch command), then merge. A first operational use is a real `release swarm` instruction from the owner; no live launch is a test fixture.
**Deferred:** adding `tests/test_release_scope.py` to `.github/ci_scope.py`'s `FRONTIER_TESTS` (so a PR touching only that test is classed as frontier tooling, not unknown scope). `release_preflight` counts `.github/ci_scope.py` as performance-relevant, and the 0.5.25 candidate's §5c/§3.5 evidence is in flight, so that one line waits until after Deploy Release. Without it such a PR just runs the full suite.
**Caveats:** the projection's residuals stand (one-level dependencies; unregistered recalibration/preflight work is not modelled; "awaiting i9 bundle" read from action text). `free holds` was 0 at the live check, so even an eligible action would have bounded to zero then.
**Incidents:** none
**Utility:** 2 | `release swarm` has a documented, tested command whose bound the launcher can use directly.
