claim: rle1-raw-unrle-adopt
by: claude
outcome: done
evidence: PR #1703 (head ed8fcc71 for the bench); CI Benchmark 46337139805 vs base e2f1c054; docs/notebook/2026-11-30-rle1-raw-unrle-adopt-registration.md

**What was asked:** take one; `brief` offered this P2 build, and its release gate (v0.5.21 tagged at a9616449) had already passed.
**What I built:** `src/rle.rs` from `build/rle1-split-arm-b` (c9eda6a2) with both `black_box` layout placebos removed. `unrle` on AVX2 now calls the raw-AVX2 `unrle_avx2_2load` directly (62-byte strides, two compares, AVX2 literal copies and run fills, no hot-loop memcpy/memset/vzeroupper). The 4-load `unrle_avx2` and the unused 2-load `find_runs` arm are deleted, so the PR removes unsafe code and adds none beyond c9eda6a2's. `find_runs` is master's. Tests are c9eda6a2's.
**Rule (frozen before data, committed in the bench head):** PERFORMANCE-POLICY §2 unchanged; one run decides. The claim's draft 2% secondary bar was not adopted, because the layout-only placebo already fails it on this runner class. That choice was written down before the data.
**What I found:** ACCEPT on every clause.
- Text 1T is −6.6% (−7.3, −5.9). Runs are −5.7..−6.9% and onebyte −8.3..−10.2% at every thread count. Wikidata is neutral (−1.2..+0.1%, all inside noise).
- No cell is slower beyond noise. The largest secondary points are random 1T +3.3% and pattern 2T +3.4%.
- Peak RSS grows at most +4.4% (pattern 2T). Every run gave the same bytes.
- RLE1 stage: −45.1% (−45.5, −44.7). Whole-stage total: −2.4%.
**Exactness:** `cargo test --release` all green (lib 218 passed); Miri with `-Ctarget-feature=+avx2,+bmi1` on `rle::tests::miri_*` 3/3; objdump: `unrle` relocates to `unrle_avx2_2load`, and no `unrle_avx2` symbol remains; fmt and clippy clean.
**What changed:** claim done; surface row R records the adoption; the notebook registration holds the rule and the table.
**What's next:** this is a default-path `src/` change, so `brief` will show release due (P1). The next release needs RELEASING §3.5's i9 gate. On the i9 the expected gain is small: RLE1 is about 1% of a Wikidata decode, and the forecast is about 0.5–1% at 1W. The bigger wins are on text and run-heavy input.
**Caveats:** one CI run on one 4-vCPU AMD runner. No i9 evidence for this kernel alone. Text 2T/4T have wide intervals.
**Incidents:** none
**Utility:** 3 | ships an exact −45% RLE1 stage cut as the default, removing a kernel and a layout question.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** a clean pass under the unchanged policy after three layout-confounded STOPs. **Friction:** the integration's PR footer tripped `no-ai-attribution`; stripping it is a manual step.
