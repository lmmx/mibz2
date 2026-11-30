# rle1-raw-unrle-adopt: frozen decision rule (C1a)

Frozen 30 November 2026 by the claim's taker, before any data, and committed in the PR head
before its first CI Benchmark run.

**Candidate:** `src/rle.rs` only. `unrle` dispatches the raw-AVX2 `unrle_avx2_2load` (two
adjacent-byte compares over 62-byte strides, direct AVX2 literal copies and run fills, no
hot-loop `memcpy`/`memset`/`vzeroupper`) with no switch and no `black_box`. The 4-load
`unrle_avx2` is deleted. `find_runs` is master's (the 2-load `find_runs` arm and its placebo
are deleted). Tests are `c9eda6a2`'s. Not an adoption registration in the C6 sense: it changes
no production default outside PERFORMANCE-POLICY.md, so it merges under that policy's own rule.

**Data:** the PR's own CI Benchmark (head against its merge base), the workflow's own rounds,
threads and corpora. One run decides.

**Rule:** PERFORMANCE-POLICY.md section 2 as written, unchanged:
1. a primary gain (`wikidata` or `text` faster beyond noise at some thread count);
2. no primary loss beyond noise at any thread count;
3. secondary losses: up to 5% (point) accepted and listed in the PR; 5-10% only with the
   twice-the-loss primary-gain condition; over 10% needs Louis;
4. peak RSS: no corpus grows by more than 10%.

**The lone-secondary-miss question the claim asked to settle before data.** The claim's draft
used a stricter 2% secondary bar, which the layout-only placebo (run 46326237980) already
fails on this runner class (+3.0% random 2T, +7.5% pattern 2T). That bar is *not* adopted: the
standing policy's rule 3 is the adjudication, with no re-run of a secondary cell ("One bench
run decides"). Only a flagged primary regression gets one re-run, per policy; if it shows
again, it stands (STOP, scoped dead-end row). A class-B setup failure re-runs only the failed
job. The 2% reading is reported beside the verdict, informatively, and decides nothing.

**Exactness (all required):** `cargo test --release` green; Miri with `+avx2,+bmi1` on the
`rle` tests clean; the bench's output hashes agree between arms; objdump shows `unrle` calling
`unrle_avx2_2load` and no 4-load `unrle_avx2` symbol.

## Result

(filled after the run)
