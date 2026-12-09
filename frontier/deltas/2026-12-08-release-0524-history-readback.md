claim: release-0-5-24-history
by: codex
outcome: partial
evidence: evidence commit d68f5e657f5ca3e7b1b7e08baee13860a8b93f18; release-scaling/run-20261207T094646Z.tar.gz; sha256 dee3b144647a9dce824dc5f8329b626058388d8b63db1e8cba97223b9e7ae9a3; attempt bench-release-scaling/20261207T094641Z-a62c6de6e99e
verdict: INVALID for the intended 0.5.24 versus 0.5.23 comparison

**Asked:** complete the latest partially published release's benchmark History update.

**Identity verification:** fetched the exact evidence commit named by the receipt. Its bundle SHA-256 equals both the receipt and sidecar above. `commit.txt` is `a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0`, the peeled `py-0.5.24` tag. However, the first line of `console.log` is `bench-release-scaling: v0.5.23 against v0.5.22`, and `recorded/meta.json` labels `mibz2` as `0.5.23` and the comparison binary as `0.5.22`. All 240 rows are error-free and have matching output length/hash; this establishes byte parity for the measured pair, not the requested release identities.

**Cause:** `.just/bench.just` fetches and selects only `vX.Y.Z` tags. Crate publication failed before creating `v0.5.24`; the Python tag alone exists. The checkout pin in the queue receipt is the harness's revision, not proof of either built release. The successful receipt and archive remain immutable. Their measured older pair is not imported as 0.5.24, nor pooled into the existing historical figures as a selected repeat.

**Changed:** History and the 0.5.24 changelog now expose missing scaling evidence and partial publication. The changelog's release comparison links to the existing Python tag, and its summary distinguishes the reverted pinned-4 retune from shipped behavior. The bounded reporting successor leaves the original release's owner-only crate blocker intact.

**Next:** integrate `release-scaling-tag-selection`, then use an explicit, verified pair `py-0.5.24` against `v0.5.23`, through an owned reviewed queue recipe under existing standing authority. Verify both full source identities before timing; preserve the new receipt/bundle and record it without relabelling this attempt. Then import the new `recorded/`, replace the missing-data notice with the measured summary and verify fresh/returning History views after deploy. No publication exception and no gate waiver follow from this readback.

**Validation:** `test_bench_release_scaling.py` (3 tests) and `test_release_notes.py` (12 tests) pass; both generators run successfully. The 11 prose tests pass and `frontier.py check` reports 0 errors, 0 warnings. A strict site build passes with no issues (the Python documentation inventory fetch is blocked by this environment, nonfatal). Independent read-only checks confirmed the bundle identities and caught the release-note parser truncating a qualifier placed after a PR link; the qualifier now precedes the links, and an assertion on generated JSON confirms it is retained. Live deployment remains to verify after integration.

**Utility:** 2 | prevents an older pair from becoming fabricated 0.5.24 history; makes the remaining reporting dependency explicit.
