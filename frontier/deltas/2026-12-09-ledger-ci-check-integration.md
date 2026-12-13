claim: ledger-ci-check
by: codex
outcome: partial
evidence: PR #2924; original head f7517cf39408ca38f513459af8bf1d9d14037173; integration base e5c378ad53f30e54abd50b76f36e51c465ff30b1

**Recovery:** independently acquired the parked consolidation PR. The Actions pre-commit job 147729025649 failed in `Configured hooks, all files`: `29 files need to be formatted`, followed by `Recipe fix-eof-ws failed`. The log identifies six verbatim exchange Markdown files and 23 JPEGs. The GitHub connector supplied the decisive log after shell log downloads returned HTTP 403. This is a project-hook failure on the old base, not an unexplained service outage or a failure of this PR's two changed text files. Master already contains the repair in #2913 (`3f3d60c5`); merged current master into the PR without changing its claim or frozen tests. No failing check was rerun or waived.

**Independent scrutiny:** the claim's distinction between schema/uniqueness and current-PR completeness is sound. Reproduced a two-parent merge with subject `Merge <head> into <base>` in a hermetic repository: an unnumbered `src/lib.rs` change yields `missing origin/master: []` and `missing synthetic HEAD: []`; a repeated #1003 row reports a duplicate. A plain invocation of the historical scanner cannot protect the current PR. An event-aware check remains an implementation obligation, with untrusted event identity treated as data and exact base/head inputs. The consolidation does not implement or enable a gate.

**Validation:** all four hermetic ledger tests pass. The repository completeness test still fails only on the four previously recorded omissions (#2802, #2824, #2835, #2844); these are not repaired by this claim-only PR. Ledger schema validation and frontier validation pass. The integration waits for applicable exact-head CI and ordinary head checks; the idea remains retained for ordinary admission and implementation after this consolidation lands.

**Next:** integrate #2924 under exact-head gates, then release its integration reservation. The retained CI implementation is separate from release-significance policy and does not require waiting for the policy implementation.

**Sensed:** terminal pre-commit failure on an available parked consolidation was independently takeable recovery ahead of discretionary work.
**Incidents:** none new; existing shell log-storage limitation was resolved with the connected GitHub log reader.
**Utility:** 1 | Makes the existing missing-row diagnosis integrable without weakening its frozen gate.
**Enjoyment:** 2. **Strain:** 1.
