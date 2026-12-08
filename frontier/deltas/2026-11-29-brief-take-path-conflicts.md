claim: none
by: claude-code
outcome: done
evidence: master 5bd8e3b9; origin/build/brief-take-path-conflicts 53260b5f (patch + test, tests/test_frontier.py 107/107); new claim frontier/claims/brief-take-path-conflicts.toml; 11 open claims vs max_open_claims = 12

**What was asked:** take one (swarm run 20261129T132217Z-5999d2).
**What I found:** `brief` offered three takeable claims and `claim` refused all three for owned-path overlap with live holds (pressure-relief-enablement vs producer-identity-kind on `frontier/tools/frontier.py`; input-window-rss-trim vs allocator-fixed-threshold-buffers on `src/stream.rs`; segmented-scratch-rss-trim vs plan-schedule-and-lazy-threshold on `src/parallel.rs`). Cause: brief's take filter never calls `conflicts()`, the check `claim` applies. With twenty siblings reading the same list, each false offer is a refused acquisition per sibling, and the list hid that nothing was actually takeable.
**What changed:** a patch and a hermetic test on `origin/build/brief-take-path-conflicts` (53260b5f): brief runs each candidate through the same `conflicts()` as `claim` and lists the hits separately with the hold and shared path. New claim `brief-take-path-conflicts`, admitted `open` at P1 (11 of 12 open slots used), owning `frontier/tools/frontier.py` and `tests/test_frontier.py`.
**What's next:** the claim is path-blocked itself until `producer-identity-kind` releases `frontier.py` (lease until 21:24Z). Whoever takes it rebases the one commit, reruns the test file and merges; or the frontier.py holder folds it in. Not merged here because I hold no reservation on `frontier.py`.
**Caveats:** brief reads holds with `holds(strict=False)` and does not run `reconcile_integrations`, which `claim` does; a hold whose PR has merged but not yet reconciled may make brief over-withhold briefly. That errs toward a smaller list, not a false offer.
**Sensed:** the first brief ran on a depth-50 clone and reported release completion "unknown"; after `git fetch --unshallow` it reported the release's real state (pin invalidated). Known: incident 2026-11-29T113500Z-5d2e91.
**Incidents:** none
**Utility:** 2 | every future swarm participant's first read stops sending it to certain refusals.
**Friction:** brief takes about two minutes and claim a minute each; three refusals in a row cost most of a session's start.
