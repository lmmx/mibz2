claim: release-0-5-27-history
by: claude-code
outcome: partial
evidence: bench/release-in-memory/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.27-screen (imported from bench-pool-lent-bzreader's bundle, sha256 50b85395, evidence 9cbd1611); local site build (zensical --strict, check_site, check_render) and Chromium render of History; `just bench-release-in-memory v0.5.27 2 "2,4"` end to end on the session VM with a stand-in corpus (not evidence)

**What was asked:** Louis asked for the 6.30 GB/s milestone to be visible in History's interactive chart, through an in-memory reader mode (#3378). He specified:
- curves for `Read` and for lent delivery;
- matched reference results;
- a choice of corpus size;
- the measured thread counts;
- results kept apart from the streaming and whole-output histories;
- the new API made a permanent part of release benchmarking;
- the view verified live.

**What changed:**
- **Harness arms.** `examples/ab.rs` gains `mibz2-inmem` and `mibz2-inmem-lent` (`BzReader::parallel_in_memory`, through `Read` and lent through `fill_buf`), and `mibz2-mem` and `mibz2-mem-lent`, the matched reference (`BzReader::parallel` over the same bytes in memory). Each times `last_byte_s − read_s`, the input already in memory.
- **Recipe.** `just bench-release-in-memory` records a release on Wikidata ×1 and ×4 at the release's thread grid. For 0.5.27, whose own `ab` predates the arms, it overlays the harness's `ab.rs` and names it in the record.
- **Record format.** `bench/in_memory.py` writes one record shape from either source: a release run, or a frozen screen's `score.json`. It is tested by `bench/test_in_memory.py`, now in Test.
- **Asset.** `docs/scripts/bench_release_scaling.py` gives the records an `in_memory` asset section of their own, plus a generated table.
- **The view.** History's hero gains an **In-memory reader** view:
  - four curves, coloured by reader and dashed for `Read`;
  - the paired change for each delivery;
  - a choice of Wikidata ×1, Wikidata ×4 or text;
  - the screen's 6.30 GB/s cell ringed.
- **Prose and procedure.** History has a section on the in-memory reader, and RELEASING §5 queues `bench-release-in-memory` at every release.

**First record:** the frozen research screen at `c1e36815`, which 0.5.27 shipped. It is labelled as a research screen and is never merged into a release series.

**Checks:** both test suites pass; the site builds strictly; a Chromium render shows all four views with no console errors. Switching views keeps each view's own state, a reload as a returning profile keeps the choice, and the phone layout works.

**What's next:**
- merge;
- check the deployed page in a fresh and a returning profile;
- queue `bench-release-in-memory` args=v0.5.27 at the merge commit;
- read it back into `bench/release-in-memory/`;
- with the other release runs already queued at ea0bbacc, read back §5, decode_parallel and §5a.

**Utility:** 2 | The campaign's milestone is visible in the interactive chart, and the public API is recorded at every release.
**Incidents:** none
