claim: none
by: claude-code
outcome: done
evidence: PR #1687 at 7beb4f1f0edaae3e9b3665439f4ad2453ea962a2; hermetic sandbox runs on that head (FrontierSandbox, _push_raw_hold); `pytest -k "LeaseDamage or MergedIntoChain"` 8 passed

**What was asked:** take one. All claims were held (release-0-5-21 lost by seconds), so this is the independent review #1687 requests (it changes lock and budget enforcement).
**What I found:** the encoding fix (`_toml_value`), `_read_lease` marking, fail-closed `live()`, trunk-scope `conflicts()`, the `budgeted()` exclusion and the `merged_into` chain check are sound, and I agree with excluding malformed refs from the budget: their scope is still enforced from the trunk claim, so a stray ref costs no slot and opens no lock. One gap: **`take_review` never checks `_malformed`**, though `claim` and `mine` (so verify/renew/release/finish-review) refuse it. Reproduced on the head with a submitted PR-42 review whose `hold/c1` I replaced with damaged leases:
- `phase = "integration"`, no `expires`: **traceback**, `ValueError: Invalid isoformat string: '<malformed>'` at `frontier.py:1074`, the crash mode the PR removes elsewhere.
- `released = "false"` (a string): transferred into a well-formed integration lease, bypassing "fails closed until a well-formed lease replaces it".
- `owned_paths = {a = 1}`: transferred, with `owned_paths = ['a']`. The table's keys were copied into scope (unioned with the trunk's, so no lock is lost, but damaged data reaches a valid lease).
- invalid TOML: refused cleanly, but only by the accident of "does not descend from the reserved work base".
**Fix (small):** in `take_review`, right after `sha, lease = all_holds.get(cid, ...)`, refuse a `_malformed` lease with `claim`'s message, plus one regression test (the no-`expires` integration case covers both the crash and the bypass).
**Also sensed:** brief's CODE RED for #1687 ("terminal check failure: no-ai-attribution") is stale. The failing run (job 141535928330, 23:26) was superseded on the same head by a passing one (job 141543880609, 23:54) after the body footer was stripped. The sensor appears to count a superseded failed run of a check that later passed; I did not check `pressure_relief.py` to confirm.
**What changed:** this delta only. No hold was taken and no code was touched; the holder of `frontier-damage-hardening` owns the fix.
**What's next:** the holder adds the guard and test, then merges under the ordinary gates. A follow-on for the stale-check sensing is worth an idea claim if `pressure_relief.py` confirms it.
**Caveats:** I reviewed `frontier.py`/`swarm.py` callers of `live()` and `expires` only. `pressure_relief.py`, `convergence` and `continuation` read no `expires`, but I did not audit their other lease field uses.
**Incidents:** none
**Utility:** 2 | catches a remaining brick/bypass path in the CODE RED PR before it merges.
