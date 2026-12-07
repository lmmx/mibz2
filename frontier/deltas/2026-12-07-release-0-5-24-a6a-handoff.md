claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: PyPI mibz2 0.5.24 (tag py-0.5.24, a62c6de6); crates.io max_version 0.5.23; release-scaling/run-20261207T094646Z (origin/evidence d68f5e65, sha256 dee3b144647a9dce824dc5f8329b626058388d8b63db1e8cba97223b9e7ae9a3); crossover/run-20261207T100115Z (origin/evidence dd2b9517, sha256 427f441b7a72313bec44f9fd1e0528c45525f17c294bd0f8b494ca654a652fb2); fix branch fix/crate-package-size at 3b6836792b3b092ad58f07a15d1bceea9c72f236 (all checks green)

**Handoff: the release is published on PyPI; crates.io and the post-tag records remain.** The hold is released. Each action below is independently takeable under this claim.

1. **crates.io (waits on the owner; see the claim's `needs_louis`).** Two things are pending.
   - The packaging fix: PR #2713 (`fix/crate-package-size` at `3b683679`, every check green, package 2.1 MB, `cargo package` verifies, plus the `bench/moonshot/Cargo.lock` refresh to 0.5.24 that master also needs). It was **closed without merging at 10:19:00Z by the shared account**, two seconds after #2714 merged. No workflow ran then and there is no comment, so whether the closure was deliberate is unknown, and this session did not reopen it.
     - **Incident:** an unexplained closure.
     - **Next:** if the owner does not object, reopen #2713 or re-open it from the same branch, then merge under the head-sha gates.
   - Then the 0.5.25 follow-up publication, under the owner's decision (recommended: a `decisions.md` §3.5 exception bound to base v0.5.23 and the 0.5.25 candidate, covering only the version bump and the packaging exclude; the decoder is byte-identical to the gate-passed `fad4dc5a`).
2. **§5 release scaling (ready to read).** `bench-release-scaling` at `a62c6de6` returned with exit 0 (receipt `receipts/bench-release-scaling/20261207T094641Z-a62c6de6e99e/`).
   - Fetch the bundle above and check its sha256 against the receipt and the `.sha256` sidecar.
   - Copy its `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.24/` and commit it.
   - Check that the live History page opens on "0.5.24 against 0.5.23".
   - Report within-mode ratios where a pooled ratio moves (RELEASING §5.4).
   - Then retire the `bench-release-scaling` queue row.
3. **§5a crossover (ready to read).** `bench-crossover` at `a62c6de6` returned with exit 0 (receipt `receipts/bench-crossover/20261207T100110Z-a62c6de6e99e/`).
   - Read it under the §5a.3 rule.
   - Record the verdict, moved or not, in the CHANGELOG section.
   - Retire its queue row.
4. **§6 CHANGELOG notes**, in the style of #210:
   - #2663, the guarded A6a V2. On the i9, Wikidata wall time is 0.897–0.970 at 4–12 threads in the C6 adoption run. The final preflight against v0.5.23 gives Wikidata 8T 0.922, 10T 0.927 and 20T 0.961, with no primary loss.
   - §3.2 CI bench on AMD EPYC 9V74: no wall regression.
   - The §5c verdict: pinned 4-thread lazy 3/12 was adopted (Wikidata 0.7749) and then **reverted** (#2709) after the §3.5 gate showed text 4T 1.0373 [1.0133, 1.0619]. The trims stay as before.
   - The §5 and §5a figures once they are read.
   - Then the §6a reader review.
5. **Scoped finding, not registered:** at pinned 4 threads, lazy 3/12 cuts Wikidata wall 24% and peak memory 51%, but costs text 3.7%. A route-aware cell (text on the Segmented route kept eager) would be the natural rescue.

**Incidents:** #2713 was closed unmerged by an unknown actor. Packaging has no size check: the crate grew past crates.io's 10 MB limit unnoticed, and #2713 fixes the cause, not the detection.
**Utility:** 2 | an exact, takeable handoff of the release's remaining obligations, after its software reached PyPI users.
