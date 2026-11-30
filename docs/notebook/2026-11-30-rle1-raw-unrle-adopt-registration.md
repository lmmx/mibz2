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

## Result (read 30 November 2026)

CI Benchmark run 46337139805, head `ed8fcc71` (this rule committed in it), base `e2f1c054`,
AMD EPYC 9V74, 4 CPUs on 2 cores, threads 1, 2, 4, 10 rounds. Same bytes on every run.

| corpus | 1T | 2T | 4T |
|---|--:|--:|--:|
| wikidata | −1.2% (−2.4, +0.1) | −0.9% (−2.4, +0.6) | +0.1% (−2.2, +2.5) |
| text | **−6.6% (−7.3, −5.9)** | +2.1% (−2.9, +7.3) | −2.9% (−10.1, +4.9) |
| runs | **−6.4%** | **−5.7%** | **−6.9%** |
| onebyte | **−10.2%** | **−8.3%** | **−8.7%** |
| pattern | −0.9% | +3.4% (−8.3, +16.6) | −0.4% |
| random | +3.3% (−0.5, +7.2) | −1.0% | +2.2% (−0.2, +4.7) |
| records | +1.3% | −1.4% | +0.3% |

Stages (wikidata, 1 CPU): RLE1 0.19 → 0.11 c/B, −45.1% (−45.5, −44.7); total −2.4%.
Peak RSS: largest growth pattern 2T +4.4%; wikidata 4T +1.7%.

1. Primary gain: PASS (text 1T faster beyond noise).
2. No primary loss: PASS (no primary cell slower beyond noise).
3. Secondary: PASS, none slower beyond noise; points over 0 listed: random 1T +3.3%,
   pattern 2T +3.4%, random 4T +2.2%, records 1T +1.3%, records 4T +0.3% (all under 5%).
4. Memory: PASS (all within +4.4%).

Informative 2% reading: no cell is slower beyond noise, so no cell misses even at 2%.
**Verdict: ACCEPT.** Merge as the default.
