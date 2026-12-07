claim: decoder-composition--ledger-2616-research-row
by: claude-code
outcome: done
evidence: frontier/ledger.tsv; `git show 286de10c48 -- src`

**What was asked:** `take one`; the brief's first routine P1 was `release-due-unclaimed`: one default-path software commit on master since v0.5.23.
**What I found:** the one commit is #2616 (`286de10c48`), the interval-cut emitter consumer test. Its `src/` change is a `Substitute` type and `set_substitute`/`substitute` hook in `src/ideal/construction.rs` (a module compiled only under `ideal-construction`, `src/ideal/mod.rs:13`) and a Record-mode branch in `src/open.rs` inside `#[cfg(feature = "ideal-construction")]`. The default build is unchanged. `release_due` counted it as default only because #2616 had no ledger row (`ledger.py --missing` reported it), and an unledgered commit fails toward releasing. #2341 and its revert #2394 already net out, and `cc2dfab6` is classified experimental through its claim's PR #1943.
**What changed:** one `experimental`, `not measured` row for #2616, following #1943's precedent for the same research feature. `ledger.py --check` and `--missing` pass, and `_commits_since_tag()` now reports no default-path commits, so no false 0.5.24 release opens.
**What's next:** nothing for this release signal. A real release opens when default-path software merges.
**Caveats:** ledger data only. No measurement and no decoder code.
**Incidents:** none
**Utility:** 2 | removes a false P1 that would otherwise send the next agent into a full §3.5 i9 release gate for a build-identical candidate.
**Enjoyment:** 2. **Strain:** 1.
