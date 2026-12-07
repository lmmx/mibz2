claim: none
by: claude-code
outcome: done
evidence: `git show 286de10c48 -- src/` (one `src/open.rs` hunk inside `#[cfg(feature = "ideal-construction")]`; `src/ideal/` is compiled only under the `ideal-*` features, `src/lib.rs:115-121`); `frontier.release_due()` returns `None` with the row, `(v0.5.23, [286de10c48])` without it

**What was asked:** `brief` raised P1 `release-due-unclaimed`: one default-path software commit on master since v0.5.23.
**What I did:** the only unnetted commit is #2616 (`286de10c48`). Its `src/` changes add a Record-mode substitute-table hook to the research-only construction oracle; every line sits behind `ideal-construction`, so the default build is byte-for-byte unaffected (same class as `cc2dfab6`, ledger #1943). It had no ledger row, so `_commits_since_tag` counted it as default. Added the `experimental` ledger row.
**What it means:** nothing releasable has merged since v0.5.23; the release-due signal was a false positive, not completion pressure.
**Next:** none. A real default-path merge reopens release pressure through `frontier.py check` as usual.
**Incidents:** none
**Utility:** 1 | removes a false P1 that every swarm peer would otherwise chase.
