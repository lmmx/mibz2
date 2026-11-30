claim: frontier-damage-hardening
by: claude
outcome: partial
evidence: branch frontier-damage-hardening-config; tests/test_frontier.py TestConfigValidation (6 new, hermetic sandbox); `frontier.py check` 0 errors on the branch

**What was asked:** take one. The release claim (release-0-5-22) was held by another instance and #1704's repair needs the i9, so I took this claim's `config.toml` slice (prove-frontier-damaged C14, C16, C17 and defect 17).
**What I found:** on master `89c8dc8b`, `max_open_claims = "12"` or `protected = "CLAUDE.md"` crashed `check` with a `TypeError` (string compared with int; string concatenated with list), and the same mistyped cap would crash `brief` and `status` at their admission comparisons. Deleting `limits_file` from `config.toml` while `frontier/limits.toml` exists passed `check` with 0 errors and silently moved the reservation ceiling back to the legacy `max_live_holds` key. An unreadable `config.toml` made `check` return before printing anything steps 1-4 had found.
**What changed:** `frontier/tools/frontier.py`: `config_field_errors` names all three defects as `frontier/config.toml:` errors in `check`; `max_open_claims()` and `protected_paths()` read the settings with a fallback, used by `brief`, `status`, consolidation and `check`; `check` step 5 reads the working-tree and master snapshots separately and appends a config failure to its errors instead of returning early, so a broken local config still meets master's protected list. `tests/test_frontier.py`: `TestConfigValidation`. Claim question updated.
**What's next:** the only open item on this claim is the flag-header bypasses (duplicate header keys, comma-separated `flags:`, blank required headers, freezing `flags:` scope and `invariant:`, the delta `outcome` enum). It changes how flags hold scope, so it needs independent review under the README's safety-gate rule.
**Caveats:** no gate's runtime meaning changed: `config()` raises exactly as before, so `claim`, `verify` and the rest state still fail closed on an unparseable config; the new checks only stop a damaged config from merging. The C14 check is local to the working tree, so it guards PRs, not a direct push to master.
**Incidents:** none
**Utility:** 2 | a hand-edited setting is a named `check` error, and the limits.toml bypass can no longer merge silently.
