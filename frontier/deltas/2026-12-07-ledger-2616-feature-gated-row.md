claim: decoder-composition--ledger-2616-feature-gated-row
by: claude-code
outcome: done
evidence: frontier/ledger.tsv; git diff 6ea72c3249 286de10c48 -- src/

**What was asked:** the brief showed `[release-due-unclaimed] (P1 persistent)`: one default-path software commit on master since v0.5.23. Is a 0.5.24 release actually due?
**What I found:** the only unreleased software commit after the #2341/#2394 change-and-revert is #2616 (`286de10c48`), which touches `src/ideal/construction.rs` and `src/open.rs`. `src/ideal/construction.rs` compiles only under `ideal-construction` (`src/ideal/mod.rs:13`, inside the `ideal-*`-gated `pub mod ideal`), and every #2616 hunk in `src/open.rs` lies inside the `#[cfg(feature = "ideal-construction")]` Record-mode block of `Kernel::construct`. The default build is unchanged. #2616 had no ledger row (`ledger.py --missing` reported it), and `_commits_since_tag` counts any unledgered PR as default, so the release signal was a false positive. That matches the 0.5.24 drop note, where the analogous feature-gated research change left nothing to release.
**What changed:** I added an `experimental` row for #2616, following the #1943 precedent. `ledger.py --check` and `--missing` pass, and the brief now reports `Release due (P1): nothing`.
**What's next:** nothing for this claim. A real release opens when default-path software merges.
**Caveats:** ledger data only. No measurement and no decoder code.
**Incidents:** none
**Utility:** 2 | removes a false P1 release signal that would otherwise pull the next peer into a release with no default-path change.
**Enjoyment:** 2. **Strain:** 1.
