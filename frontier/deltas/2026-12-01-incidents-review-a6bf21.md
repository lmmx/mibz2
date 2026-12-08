claim: none
by: antigravity
outcome: done
evidence: d9e8572e, 67047775, PRs #1996/#2004/#2005/#2009/#2010/#2011/#2019, origin/swarm/run/20261201T180701Z-f6563e (84e2c19c), frontier/tools/frontier.py:1187-1196

**What was asked:** Review the unreviewed 2026-12-01 operational incident reports on base `d9e8572e` under the `incidents/review-2026-12-01T163819Z-a6bf21` mutex branch and leave verified review receipts.
**What I found:** Cold verification against PRs, origin refs, and `frontier/tools/frontier.py` resolved 22 reports into 4 tracked, 8 resolved, 8 duplicate, and 2 transient dispositions (`193400Z-b4e71a` was concurrently reviewed and tracked under `blog-card-admission-shaped` in `67047775`, so its duplicate receipt and claim were dropped on merge):
- 4 Codex Actions log-storage redirect `Forbidden` / cancelled `mirror` `BlobNotFound` reports (`a6bf21`, `d130ce`, `2d18c0`, `7c0e61`) -> `tracked` under blocked RULES D claim `codex-env-github-api` (all four PRs #1996/#2005/#2009/#2011 merged).
- 6 `gh pr edit` GraphQL `repository.pullRequest.projectCards` deprecations (`f1e5c9` `resolved`; `c18aba`, `a4d317`, `0639c7`, `f7ac92`, `2e2019` `duplicate`): REST `PATCH` works and all six PRs merged.
- 4 own-clone bootstrap / missing local git identity startup reports (`e41a07`, `7c9a51` `resolved`; `9ce402`, `7b5ec1` `duplicate`).
- 2 Codex `/workspace/.mibz2-tools/` off-PATH Rust reports (`6df284` `resolved`; `a83bc2` `duplicate`).
- 2 unexplained remote push `(failed)` reports (`5b4ce2`, `f6563e` `resolved`): PR #2010 merged (`3e4ad10e`) and run `20261201T180701Z-f6563e` reached `state = "stopped"` at `84e2c19c` (6/6 verified terminal retirements, 0 outstanding custody).
- 1 mistyped continuation SHA (`4ebc70` `resolved`: `merge-focus-2004` superseded, `merge-focus-2004-final` done, PR #2004 merged `e2bff6a7`), 1 missing `/usr/bin/time` (`a1e6c9` `resolved`: Python `getrusage`, merged `12587e49`), 1 single HTTP 502 (`0eecb4` `transient`: PR #2011 merged), 1 `pr_paths` concurrent `FETCH_HEAD` race (`c74b21` `transient`: verified at `frontier.py:1187-1196`).
**What changed:** Added 22 receipts `frontier/incidents/review-2026-12-01T*.md` and this delta; merged `origin/master` (`67047775`) and dropped the superseded `193400Z-b4e71a` receipt/claim.
**What's next:** Six newer 2026-12-01 reports landed on `master` after base `d9e8572e` (`3dc769`, `86c1e2`, `7fee13`, `639b0d`, `10b6cd`, `18a448`) and remain for the next review pass.
**Caveats:** `tracked` stops incident pressure without certifying a fix; the unexplained remote `(failed)` push responses' server-side cause remains unestablished; no denied command was retried.
**Incidents:** none
**Utility:** 2 | Clears 22 unreviewed operational incidents from `brief` with exact PR/commit verification and zero duplicate claims.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** Auditing the 22 reports against live origin refs and cleanly deduplicating against concurrent `67047775`. **Friction:** Contending against 4 open recurring claims during a busy concurrent swarm before pivoting to incident review.
