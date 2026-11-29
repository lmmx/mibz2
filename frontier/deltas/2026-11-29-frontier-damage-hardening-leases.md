claim: frontier-damage-hardening
by: claude-code
outcome: partial
evidence: branch ops/frontier-damage-hardening on master 34160f8a; frontier/tools/frontier.py, frontier/tools/swarm.py, tests/test_frontier.py; live `frontier.py holds` against origin's 170 hold refs

**What was asked:** the claim's first two items, each of which alone bricks the swarm: `write_lease()`'s quoting and `holds()` crashing (or silently dropping) on one damaged `hold/*` ref; plus the carried `merged_into` chain test from incident 2026-11-29T145600Z-c7e1a9.
**What I found:** both defects still live on master. Origin already carries one damaged lease: `hold/selftest-cas` (26 November, `holder = "a"`, no `expires`, no `released`), which master reads as expired via the `1970` default, so it is invisible rather than reported.
**What changed:**
- `write_lease()` encodes every value through `_toml_value()` (JSON string escapes, which are TOML basic-string escapes); `--by "o'reilly"` and `--by 'bot"quote\x'` round-trip exactly. Keys starting `_` are never written.
- `holds()` reads each ref through `_read_lease()`: no `lease.toml`, non-UTF-8, invalid TOML, a nested `hold/a/b` name, a non-bool `released`, a missing or naive `expires` on an unreleased lease, or non-list-of-string `owned_paths`/`mechanisms` mark the entry `_malformed` with the reason. Nothing raises, nothing is dropped.
- Fail-closed, but bounded: `live()` is true for a malformed lease, and `conflicts()` takes its scope from the claim on `origin/master` (`_trunk_scope`), so a damaged lease still blocks the striated paths and mechanisms its claim names. A new `budgeted()` (live and well formed) replaces `live()` in the three live-hold budget counts (`claim`, `take-review` revival, `swarm.py` free slots), so a stray ref cannot occupy a slot for ever. `claim` refuses the damaged id itself with the reason; `mine()` refuses it; `reconcile_integrations` skips it; `holds` and `brief`'s "Held now" print `malformed (reason)`.
- `check` follows each `merged_into` chain over the full claim set (`_merged_chain_errors`): a cycle, or a chain whose end is `dropped`, is an error; a chain ending `done`, `open` or `idea` passes. Live master passes it.
- Tests: `TestFrontierLeaseDamage` (5) and `TestMergedIntoChain` (3) in `tests/test_frontier.py`, on hermetic bare remotes.
**Decision recorded:** excluding malformed leases from the budget is a deliberate change from the 28 November prototype's wording ("counted live fail-closed"); the prototype's own code (`not v.get("_malformed") and live(v)`) already excluded them from admission counting. Counting them would let `hold/selftest-cas` hold a slot indefinitely. This changes lock and budget enforcement, so the PR is put to independent review (stop test 3; CLAUDE.md, safety/authority enforcement).
**What's next:** the claim stays open for its remaining items, none touched here: loader/validator resilience (`load_checked`, `_read_tsv_checked`, `<!-- brief -->`), claim field type/range checks, flag-header bypasses (duplicates, comma `flags:`, frozen scope), `config.toml` validation, `mark` quoting and the `subn` count, and missing-arg CLI usage errors. `hold/selftest-cas` can be cleared by anyone with a well-formed released lease once this lands; `brief` now names it.
**Caveats:** `_trunk_scope` reads `origin/master` per malformed hold per `conflicts()` call (one `git show`); with one damaged ref that is negligible.
**Incidents:** none
**Utility:** 2 | one apostrophe or one stray ref no longer stops every participant, and the lock it carried still holds
