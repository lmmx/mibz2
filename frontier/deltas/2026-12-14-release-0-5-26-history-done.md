claim: release-0-5-26-history
by: claude-code
outcome: done
evidence: #3347 (550efef2) and #3348 (7cfe1c5c) merged; Documentation site runs 49329567796 (550efef2) and 49333754791 (7cfe1c5c) success; live https://lmmx.github.io/mibz2/benchmarks/history/ checked at about 16:45Z with Playwright in a fresh and a returning (persistent) profile

**What was asked** (owner, through the launcher): import 0.5.26's release-scaling results into Benchmark History, deploy them and verify them live, on the 0.5.25 precedent. Also make History distinguish the streaming reader from whole-output `decode_parallel`, so that first-touch's gains are visible.
**What was done:**
- **#3347.** History now labels the Release scaling runs as the streaming reader (`BzReader::parallel`) and adds a "Whole-output decode_parallel" section from `bench/release-decode-parallel/`. Its first record is 0.5.26 against 0.5.25, built from the verified release-screen bundle (sha256 2027a69e). The record was re-derived with the frozen scorer's statistics, keeps the raw samples, and is labelled as an in-binary A/B. The generator writes `docs/generated/release-decode-parallel.md`, and tests were added.
- **#3348.** The 0.5.26 release-scaling run (sha256 aff3c1ee) is imported unchanged, with History prose and the §5 and §5a readbacks (delta 2026-12-14-release-0-5-26-scaling-readback.md). The team threshold has not moved.
**Live verification.** Both profiles show the same results, with no console or page errors:
- `release-scaling.json`'s newest run is 0.5.26 against 0.5.25. Wikidata at 4 threads is 2,416 against 1,616 MB/s.
- The page carries the 0.5.26 scaling paragraph and the streaming-reader label.
- The decode_parallel section renders its tables, for example Wikidata at 10 threads, 1,861 against 2,409 MB/s.
- The chart's Release scaling view, once selected, opens on "0.5.26 against 0.5.25" with full curves for 0.5.26, 0.5.25 and lbzip2.
**Not in scope, observed:** History's "What changed in" panel still names 0.5.25, because 0.5.26 has no curated product-changelog entry (#3309's opt-in changelog). That entry belongs to the changelog, which the owner keeps apart from the benchmark history.
**Process note:** after a container restart reset this checkout's git identity, the first card PR (#3344) went out with a wrong commit author. `no-ai-attribution` caught it. I fixed the identity, re-committed the card as #3346 and closed #3344 unmerged.
**Utility:** 2 | the shipped release's scaling reaches readers, and first-touch's decode_parallel gain is visible apart from the streaming curves.
**Incidents:** none
