# rle1-unrle-runtime-switch: frozen decision rule (C1a)

Frozen 30 November 2026 by the claim's taker, before any data. The claim's draft `stop_test`
stands; this file is the arm-against-arm rule it asked the taker to freeze.

**Scaffold:** branch `build/rle1-unrle-runtime-switch`, never merged. `src/rle.rs` is
`c9eda6a2`'s (raw-AVX2 `unrle_avx2_2load` beside the 4-load `unrle_avx2`, and the
`find_runs` placebo kept live by `black_box`) with the dispatch's `black_box` replaced by a
relaxed `AtomicBool` read once a call (`rle::use_4load_unrle`). `examples/ab.rs` gains
`mibz2-rle-old` (sets the switch, then decodes as `mibz2`). `.github/workflows/bench.yml` is
edited on the branch only: pull-request-mode arms become `mibz2,mibz2-rle-old,mibz2@base/ab`
and a second summary is printed against `mibz2-rle-old`. objdump: `mibz2::finish` and
`rle::unrle_in_place` each test the flag and call `unrle_avx2` or `unrle_avx2_2load`.

**Data:** ONE CI Benchmark `workflow_dispatch` on the scaffold head with `base` = its merge
base; the workflow's own rounds (10), threads (1, 2, nproc) and corpora. Arms in one `ab run`:
R = `mibz2` (raw-AVX2), O = `mibz2-rle-old` (4-load, same binary), B = `mibz2@base/ab`.

**Terms:** ab's paired wall ratios with 95% intervals. *Slower beyond noise*: the interval lies
wholly above 1. *Miss*: slower beyond noise and point ratio > 1.02 (the original clause-2 bar).

1. **Validity.** R/O on `text` at 1T must be faster beyond noise. If not, the switch did not
   discriminate: VOID; fix the scaffold; never read it as a verdict.
2. **Mechanism (R/O).** A miss on `random`, or on any other secondary corpus, at any thread
   count: MECHANISM STOP, a scoped dead-end row, next lever the run-density dispatch gate
   (run-free blocks to the 4-load kernel).
3. **Layout.** If (2) has no miss: the mechanism is clean. If R/B misses on any secondary cell,
   the loss is layout: successor claim for layout-robust shipping of the switch-free kernel. If
   R/B has no miss either, the earlier STOP did not reproduce: successor is the switch-free
   kernel's own clause-2 adoption run against its merge base.
4. **O/B** is the layout-only placebo reading; it decides nothing alone.

Peak RSS is read, not judged (both kernels write the same output). One run. A class-B setup
failure re-runs only the failed job; nothing is re-run to change a verdict. The switch is
diagnostic scaffolding; adoption is always measured on the switch-free kernel.
