# Which samples belong to the T116 walk?

The stage-3 flat symbol sum fails to reproduce the stage-2 walk on the same binaries, even though both frozen F0 instruction-ratio checks pass. Use whole-block wall times for the timing decision. Qualify inclusive walk attribution before using the PMU data to estimate overlap, stall cycles or the price of an L2 miss for T120/T124. The pinned stage-2 instruction PASS still holds. This investigation used existing profiles and spent zero i9 time.

## The same instructions seen through the two scopes

Stage 2 enables Callgrind inside every `Walk::run::<j>` and collects its callees. Stage 3 specifies a whole-process `perf report --sort symbol` with a sum of self samples for those roots plus `spill_word`, `flush_full_chunk` and `start`. Applying exactly that list to the whole-process self costs in #3010 gives the second column below. The paired walk-only profile gives the intersection and identifies both directions of error. Each row is one Wikidata pass, 431 driver blocks including 233 replay blocks.

| Width | Whole-process leaf sum, Ir | Inclusive walk, Ir | Inside walk but omitted, Ir | Outside walk but included, Ir |
| --- | ---: | ---: | ---: | ---: |
| 4 | 786,872,861 | 843,205,123 | 56,676,367 | 344,105 |
| 8 | 822,331,396 | 878,636,552 | 56,675,357 | 370,201 |
| 16 | 819,558,066 | 875,811,812 | 56,676,139 | 422,393 |

For 8/4 the true inclusive ratio is 1.04201994 and the leaf ratio is 1.04506260, a relative discrepancy of **+0.2920%**. For 16/8 they are 0.99678509 and 0.99662748, a discrepancy of **−0.0158%**. Both fit the frozen ±0.5%. A passing F0 cannot identify the scope.

The baseline copy routine accounts for 56,674,514 Ir inside the walk and 111,030,152 Ir in the whole process. Adding all copies would import a further 54,355,638 Ir from outside. The same instruction pointer occurs in both populations. A flat histogram cannot recover that split for a different event, even at infinite sample count. The width-four leaf list omits 742,661 of 12,498,204 simulated last-level read misses (5.94%) and 3,185,387 of 3,256,325 simulated last-level write misses (97.82%). These are simulated misses. Their shares demonstrate that one instruction-based correction factor cannot repair every event. Hardware retired load misses and coincident stall cycles must each be attributed in their own right.

[Stage-2 profiles and libc identification at 835e2a1e](https://github.com/lmmx/mibz2/tree/835e2a1e95ae44bf57f4985b070a4ce179675c51/research/composition-probes/t116-pinned-rust-screen) · [Frozen i9 protocol](../../../docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/t116_i9_protocol.md) · [Complete event counts and jump audit](scope.json)

## Reproduce the accounting

Run from the repository root. The SHA-256 of #3010's `results/summary.json` is `667d1b0ebf910c18532dce11e6a4383f5f100ab6032e01f27cc336acdd8a2ff4`. Running its unmodified `summarize.py` on the three assemblies and six compressed raw profiles reproduced that file byte for byte. Its whole-process footer leaves two Ir unattributed per width. The walk footer closes exactly on all nine events.

```sh
git fetch origin refs/pull/3010/head
d=research/composition-probes/t116-i9-counter-qualification
python3 "$d/scope_audit.py" | cmp - "$d/scope.json"
python3 -m unittest discover -s "$d"
```

## Acquisition handoff for the physical recipe

Keep the flat count as a cross-check. For the inclusive estimate, identify a sample by a `Walk::run::<j>` frame anywhere in its user call chain. This counts a nested copy once and excludes the same copy reached from stitching. In #3010's three x86-64 disassemblies all 28 walk root specializations have only intra-function jumps. None exits by a tail jump that would erase that frame. Check the disassemblies of the actual binaries again. The file names and the demangled symbols must agree with the pinned driver.

[perf_scope.py](perf_scope.py) consumes the Linux perf Python sample callback for one constant-period user event and one driver PID. It emits weighted sums and sample counts for the flat selection, positively identified walk, resolved outside and unresolved ancestry. Truncated stacks without a witnessed root stay unresolved. Exclusions assume faithful user-space unwinding and a complete path to the benchmark entry. Its tests cover copies inside and outside the walk, setup outside, truncated stacks, unrelated symbols and mismatched sampled IPs. These tests use synthetic callbacks. A physical perf recording has yet to qualify this reader.

In a reviewed workstation recipe, save the binary/build ID, event encoding, perf version, user-mode filter, sampled CPU, frequency and turbo state. For an existing single-event training recording with user call chains, run the following offline:

```sh
perf script --demangle -i "$recording" -s "$d/perf_scope.py" > "$capture"
```

Check sample loss, throttling, unwinding and enabled/running times on the actual target. Retain an unprofiled paired whole-block timing control to check profiling overhead. For positive walk period sum W and unresolved weight U, [f0_bounds.py](f0_bounds.py) bounds the 8/4 ratio by W8/(W4+U4) to (W8+U8)/W4, pooling equal-work matched rounds. Its input is a CSV with `pair,k4,k8` and paths to the corresponding instruction callback outputs. It checks at least 12 distinct matched pairs and 100,000 witnessed walk samples per recording. The bounds describe attribution uncertainty conditional on the recorded samples. They do not incorporate sampling variance, skid, loss or observer effects.

The hardware control remains a 4/8 training phase, then a durable forecast, then fresh 8/16 matched pairs. Preserve both scopes, every per-round counter and unprofiled wall result. Use per-pass counts for the conditional predictor and the actual 4/8 counts for the separate secant forecast. Commit the forecast with its input hash before collecting sixteen. Compute the downstream price `(S/L2_miss) × I/(C−S)` on aligned inclusive K4 counts only. Until those receipts return, the lane choice and the downstream price remain open.

The previous physical receipt identifies GenuineIntel family 6 model 165 (06-A5), i9-10900K with HT. Intel maps this model to its SKL event file. The two four-programmable-counter groups fit its published counter masks on paper. The target still has to demonstrate concurrent scheduling without multiplexing. For 48/02, cmask 0, Intel defines `FB_FULL` as the **number of requests blocked** by the lack of a fill buffer. Requests include loads, stores and software prefetches. `FB_FULL / PENDING_CYCLES` therefore has units of blocked requests per nonempty demand-read cycle. It cannot by itself supply the fraction of time that all fill buffers were full.

[Physical receipt, SHA-256 b006c6bf…](https://github.com/lmmx/mibz2/blob/79cf79011f0f405c16cb6a462c27162f1174f52f/cells-step-counters/run-20261209T094717Z.tar.gz) · [Intel CPUID map](https://github.com/intel/perfmon/blob/7680e58e5f819c9e55cce8776c6932ae0b8b88de/mapfile.csv) · [Intel SKL event definitions](https://github.com/intel/perfmon/blob/7680e58e5f819c9e55cce8776c6932ae0b8b88de/SKL/events/skylake_core.json)
