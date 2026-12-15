claim: release-0-5-28-history
by: claude-code
outcome: partial
evidence: on the i9-10900K: §5 bench-release-scaling/20261215T095833Z-0282dbd5c29a (release-scaling/run-20261215T095840Z.tar.gz, sha256 c082e39488af4f4947c404fb7bb1d09d93e2d7011183393e4d8993047965e913, evidence 559f6898; exit 0, 09:58–10:09Z); bench-release-decode-parallel/20261215T100957Z-233673b9a921 (release-scaling/decode-parallel-20261215T101003Z.tar.gz, sha256 036dbfb6e2c29def30822a1c7db755fd8212c126b779e7ba68b218f9b99aa971, evidence adf4663e; exit 0, 10:09–10:16Z); each digest verified against its receipt and its .sha256 sidecar

**What was read:** 0.5.28's two post-tag records, both 10 paired rounds over the release grid. Every arm gave the same bytes.
- **§5 release scaling, the streaming reader `BzReader::parallel`** (`bench/release-scaling/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.28/`). The figures are 0.5.27's wall over 0.5.28's.
  - **1T:** 1.351 [1.311, 1.392]: 26% less wall in 0.5.28, 800 against 602 MB/s, peak RSS 16 against 27 MB. This is #3047's routed one-thread reader. By `clock_modes.py`, 0.5.27 ran all ten rounds in the slow clock mode and 0.5.28 nine of ten in the fast mode. The only within-mode reading pairs the ten slow 0.5.27 rounds with the one slow 0.5.28 round, at 1.263, so mode occupancy may inflate the pooled figure. The two §3.5 preflights' 1T ratios (0.7397 and 0.7380, i.e. 1.352 and 1.355 inverted) agree with the pooled 1.351.
  - **2T:** 0.969 [0.951, 0.988], both builds in the fast mode for all ten rounds (within-fast 0.969 [0.951, 0.988]). So 0.5.28 is 3.2% slower at two threads beyond noise, and this is not a mode-occupancy artefact. Neither §3.5 preflight found it beyond noise (1.0072 [0.9844, 1.0305] and 1.0089 [0.9885, 1.0297] in the same direction). The two-thread path runs `StreamDecoder` workers, whose source is unchanged in 0.5.28: only `Seq`, `SeqRouted` (`src/open.rs`) and the Python handover changed. If real, it is a codegen or layout effect. **Reported, not dispositioned.** A follow-up should replicate it before any action.
  - **4–20T:** within noise. 4T 1.005, 8T 1.004, 10T 1.024 [0.958, 1.093], 12T 0.987, 16T 0.946 [0.884, 1.013], 20T 0.964 [0.898, 1.036].
  - The record's `meta.json` matches 0.5.27's apart from date and arms, and its runs.jsonl has the same 240 rows.
- **Whole-output `decode_parallel`, each release's own** (`bench/release-decode-parallel/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.28/`). The figures are 0.5.27's wall over 0.5.28's.
  - Within noise at 1–8, 12, 16 and 20T (0.990–1.010).
  - **10T:** 0.974 [0.954, 0.995], so 0.5.28 is 2.7% slower, with CPU 1.019 [1.001, 1.037]. `decode_parallel`'s code is unchanged in 0.5.28. **Reported, not dispositioned.**
  - Peak RSS 240–263 MB in both arms.
- **§5a:** not run; not triggered (published delta).

**Record id collision fixed:** the scaling record and #3427's in-memory record were both `2026-12-15-…-0.5.28`. `docs/scripts/test_bench_release_scaling.py::test_in_memory_record_feeds_its_own_view` failed on it, because the History asset keys views by id. The in-memory record is renamed `…-0.5.28-in-memory`, as its `-screen` sibling is suffixed, and the suite passes (10). The data is unchanged. 0.5.27 escaped this only because its two records had different dates.

**CHANGELOG:** the [0.5.28] section gains one release-scaling bullet, disclosing the 2T streaming and 10T `decode_parallel` cells.

**Downstream bump (§6.2):** lmmx/wikidata-pq#239 bumps `reshape/` from mibz2 0.5.7 to 0.5.28. `cargo check --locked` passes, with the same one dead-code warning as its master. It supersedes the unmerged #238 (0.5.14). It merges under that repository's bench rules (an end-to-end figure beyond noise), which is its own CI's decision, not this claim's. A harness-appended footer in its PR body was re-added on edit; that repository's CLAUDE.md asks for it to be removed, so it is left for the owner.

**What's next:** after the site deploys, check that History's Release scaling, Whole-output and In-memory views open on 0.5.28 in a fresh and a returning profile; then mark the claim done.

**Utility:** 2 | 0.5.28's one-thread gain is confirmed on the release grid, and two small post-release losses are disclosed rather than lost.
**Incidents:** none
