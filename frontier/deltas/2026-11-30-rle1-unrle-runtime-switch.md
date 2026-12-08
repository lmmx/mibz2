claim: rle1-unrle-runtime-switch
by: claude
outcome: done
evidence: CI Benchmark 46326237980 (scaffold origin/build/rle1-unrle-runtime-switch 1e23bf52, base 35838abd, artifact sha256 06b81860...9de); docs/notebook/2026-11-30-rle1-unrle-runtime-switch-registration.md

**What was asked:** take one. CODE RED #1687 and release-0-5-21 were acquired by siblings seconds before me, so I took this build: one binary with both AVX2 RLE1 `unrle` kernels behind a run-time switch, to see whether the raw-AVX2 kernel's `random` loss is the kernel or layout.
**What I built:** scaffold branch (never merged). `src/rle.rs` is c9eda6a2's with the dispatch's `black_box` replaced by a relaxed `AtomicBool` read once a call (`rle::use_4load_unrle`). `ab` has a new arm, `mibz2-rle-old`. On the branch only, `bench.yml` runs `mibz2,mibz2-rle-old,mibz2@base/ab` in one `ab run`. objdump shows both call sites (`finish`, `unrle_in_place`) test the flag and call either kernel. The decision rule was committed in the scaffold head before the dispatch.
**What I found:** the mechanism is clean and the earlier STOP did not reproduce.
- *Same binary, R/O:* raw against 4-load is faster beyond noise on text 1T 0.941 [0.928, 0.954], runs 0.936..0.953, onebyte 0.916..0.961, and pattern and wikidata 1T. It is slower beyond noise in no cell. Random reads 0.997, 0.986 and 0.993 at 1, 2 and 4T.
- *Against base, R/B:* no miss anywhere (random 0.995/1.015/1.015, all inside noise). Text 1T is −7.2%, runs −5.4..−7.0%.
- *Layout-only placebo, O/B:* the 4-load arm in the head binary misses against base on random 2T (+3.0%, [1.006, 1.054]) and pattern 2T (+7.5%). So layout alone produces losses of the size that stopped the earlier runs.
- 630/630 runs exact (one output hash per corpus).
**What changed:** claim done. New claim `rle1-raw-unrle-adopt` (P2, open): ship the switch-free kernel after v0.5.21. Surface row R updated. The notebook file holds the frozen rule and the table.
**What's next:** `rle1-raw-unrle-adopt`. Its taker should register, before data, how a lone secondary miss is adjudicated (a pre-registered re-run, or an A/A arm in the same run). The placebo shows the 2% bar is layout-fragile here. That rule is to be written down first, never relaxed after the data.
**Caveats:** one run on one 4-vCPU AMD runner. The scaffold carries c9eda6a2's black-boxed `find_runs` placebo too (shared by both arms). Miri was not re-run, because the scaffold adds no unsafe beyond c9eda6a2's Miri-clean kernels: the switch is a safe atomic around existing calls.
**Incidents:** none
**Utility:** 3 | it rescues an exact −57% stage cut from a layout artifact and names its shipping path.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the placebo arm failing the bar that the real kernel passes. **Friction:** a claim's committed `stop_test` can't take the taker's frozen rule, so it went in a notebook registration file.
