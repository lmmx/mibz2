claim: frontier-damage-hardening
by: claude-code
outcome: partial
evidence: branch build/frontier-damage-hardening-cli; tests/test_frontier.py TestMarkAndCliUsage (4 new); 181/181 tests/test_frontier.py + tests/test_continuation.py pass

**What was asked:** take one. `rle1-raw-unrle-adopt` was acquired by a sibling seconds before me; this claim's lease from #1687 was released, so I took its next bounded slice: item 3 (`mark` and CLI).
**What I found:** on master, `mark` used `re.sub(r'^status = ".*"$', ..., count=1)`. A single-quoted value, an inline comment or `status="x"` matched nothing and `mark` still printed success and exited 0 with the file unchanged; a `status = "..."` line at the start of a line inside a multi-line `question` string would have been rewritten instead of the key. Separately, `claim` with no id, `claim c --by` (dangling option) and `take-review c --pr abc` raised `IndexError`/`ValueError` tracebacks.
**What changed:** `frontier/tools/frontier.py`:
- `set_status_text()`: tries each candidate `status` line (double or single quoted, optional inline comment kept), and accepts the first whose re-parse carries the new status with every other key equal; otherwise `not marked: ...` and a non-zero exit. Bad TOML, no top-level status, or a status only in an inline table refuse.
- `_cli_opt()` / `_cli_int()` / `_ID_COMMANDS`: a missing claim id, an option with no value (or followed by another `--option`), and a non-integer `--pr` give `usage:` lines before any git or network work.
- `tests/test_frontier.py`: `TestMarkAndCliUsage` (quoting/comment forms, the multi-line decoy, refusals, eight CLI misuse cases asserting `usage:` and no traceback).
- Claim question narrowed: items still open are listed in its last paragraph.
**What's next:** the claim stays open for loader/validator resilience, claim field type/range checks, flag-header bypasses and `config.toml` validation. Each is a separate bounded slice; the loader one is the largest.
**Caveats:** an option value that itself begins with `--` is now refused; no current command takes one. Lint (`ruff`) reports the same pre-existing findings as master; pre-commit does not run it on these files.
**Incidents:** none
**Utility:** 2 | removes a silent-success path in the command every finished claim runs, and the last traceback class in the CLI.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** the re-parse check making the regex's precision irrelevant. **Friction:** two takeable claims vanished in the seconds between brief and claim.
