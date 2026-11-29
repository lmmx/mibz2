claim: frontier-cold-loop-fixes
by: claude-code
outcome: done
evidence: master 7ee1731b re-probed in a private bare clone (nothing pushed to lmmx/mibz2); origin/ops/frontier-hardening 667eb508 cherry-picked onto it in scratch; frontier/claims/frontier-cold-loop-fixes.toml
**What was asked:** take one; every claim and review takeover was held by siblings of a 20-wide swarm, so I took a consolidation hold on this idea, whose premise (`frontier.py`) changed after it was written.
**What I found:** still worth doing, but smaller. Of the 16 cold-walkthrough defects, 3 are fixed on master and 11 reproduce unchanged:
- Fixed: B1 (`continuation.py resume --manual` exists), B2 (`frontier.py --hours` refused outside 0.1..24 since #1550, `continuation.py` outside 0..8), M3 (`done` hint has `--session`).
- Still present, each reproduced: B3 `mark --status review --pr 999` writes no `pr`; B4 `check` compares `resolved_by` with the flag's own `by:` (frontier.py ~3357), not the flagged work's author; B5 `claim`/`mark` with no id raise `IndexError`; M1 `claim explore --bogus 1` acquires; M2 missing `--by` acquires as `unknown`; M4 `verify` after `release` says "has lapsed"; M5 `--help` and README step 4 omit `review`; F1 `--help` exits 2; F2 `brief --can shell,rust,repo-write` hides explore/synthesise; F3 a second `release` pushes a further commit; F4 `not held by session None`.
- Not re-probed: M6, F5's `show` timestamps.
- The preserved prototype no longer applies: cherry-picking 667eb508 onto master leaves 16 conflict hunks in `frontier.py` and 3 in `tests/test_frontier.py`. Port its fixes one at a time; don't rebase it.
- The sequencing premise (#1341, brief-state-first) is met. The current lock on `frontier/tools/frontier.py` is `producer-identity-kind` (held), plus #1484.
**What changed:** narrowed the claim's question (a dated paragraph at its head). The frozen stop test is untouched. Status stays `idea`.
**What's next:** once `producer-identity-kind` releases `frontier.py`, admit this claim and do the 11 items. B4 needs a design choice first: a flag file records no author for the flagged work, so `check` cannot compare against it. Either add an `author:` header to flags or have the checker resolve it from `scope`. `frontier-damage-hardening` shares the paths and the prototype; do the two in sequence, not in parallel. I considered merging them and kept them separate, because their stop tests differ (cold walkthrough vs 144 damages).
**Caveats:** probes ran against a local bare remote, so GitHub-only paths (take-review, finish-review) were not exercised.
**Incidents:** none
**Utility:** 1 | saves the next builder a re-audit and a failed rebase; it fixes nothing by itself.
**Friction:** with 20 siblings starting at once, every listed claim was held within the first minute.
**Retain obligations:** 409ff4d2af8f | narrowed to the 11 reproduced defects; the premise change was #1550 fixing B2, already accounted for.
