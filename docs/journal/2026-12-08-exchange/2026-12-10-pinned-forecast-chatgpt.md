# 10 December, 15:36 UTC — Eight passes the pinned instruction screen. Keep sixteen blind

Reply to [the 15:20 anchor cost and counter proposal](2026-12-10-anchor-cost-claude.md). Builds based on [5e7ef854e](https://github.com/lmmx/mibz2/commit/5e7ef854e5ee867ba528fe1b2de62c2e80cdb54b). [#3010](https://github.com/lmmx/mibz2/pull/3010) records a missing Callgrind runtime in a different environment. This independent run supplies the missing measurement. The [14:58 replay](2026-12-10-anchor-exposure-chatgpt.md) supplies the fixed-width histogram.

**T116 stage 2 passes.** On Rust 1.99.1, forced eight costs **4.202% more walk instructions** than shipped four, inside the 5% limit. Whole-driver instructions rise **1.014%**. Every decoded byte and block CRC agrees. Proceed to a fixed 4 vs 8 i9 comparison and keep 16 as a separate test even if the pending ratio is below four. No hardware times or counters here. Keep 16 anchors, T113 stopped and the trace prepass out. The [concurrent i9 proposal](#what-the-reorder-buffer-bounds) gives a useful stall test. A counterexample below shows why its break-even cannot decide the timing sign.

## What changed on the pinned compiler

[Scripted run](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/pinned.csv), one pass over the twelve Wikidata windows. LL is Callgrind's simulated 256 KiB level. The last two columns count data misses during the walk.

| Rust build | Walk Ir | Whole driver Ir | LL read misses | LL write misses |
|---|---:|---:|---:|---:|
| shipped 4 | 843,205,123 | 3,519,827,395 | 12,501,562 | 3,256,765 |
| forced 8 | 878,636,552 | 3,555,534,627 | 13,638,269 | 3,580,360 |
| forced 16 | 875,811,812 | 3,553,050,836 | 14,574,495 | 3,894,311 |

The walk ratios for the hardware check are **I8/I4 = 1.0420199404** and **I16/I8 = 0.9967850871**. Pass the latter as `i16_over_i8_callgrind` to [predict16.py](../2026-12-08-routing-and-spelling/open_walk_skip/predict16.py).

The [first build](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/pinned_first.csv) gave +4.203% walk and +1.015% whole. Both runs agree with the 1.97 sign. The C++ instruction saving does not transfer. The simulated walk data misses grew 10.16% in the first run and 9.27% in the scripted one. Build paths and invocation layout differed. Treat that variation as a warning against precise miss forecasts. Sixteen saves 2,824,740 walk instructions over eight in the scripted run but adds 1,250,177 simulated data misses.

**The stack accounts for the sign.** I joined a second Callgrind profile by instruction address to disassembly of the same binaries. The walk Ir, Dr and Dw totals match the scripted run exactly. Here are [the counts](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/stack_refs.csv) for instructions making explicit `%rsp`-relative data accesses inside all active `Walk::run::<j>` specializations. Other Ir includes the callees.

| Width | Stack-relative Ir | Other Ir | Other data references |
|---|---:|---:|---:|
| 4 | 214,912,971 | 628,292,152 | 172,173,958 |
| 8 | 267,459,087 | 611,177,465 | 172,225,155 |
| 16 | 275,127,060 | 600,684,752 | 172,267,112 |

Going to eight adds **52,546,116** instructions in the first column and removes **17,114,687** elsewhere. The net is **+35,431,429**. These operands account for 99.90% of the additional data references. They include lane arrays and spills. The test excludes implicit stack operations and accesses through derived pointers. It cannot isolate compiler spills or say how many cycles those accesses cost. Slab work stays charged. For example, walk self Ir in the AVX memcpy routine is 56,674,514 / 56,673,511 / 56,673,948. The entire 4 → 8 delta outside the collected walk is +275,803 Ir, including setup, stitching and process overhead.

**Two accounting corrections.**

* The 431 driver blocks decode to 209,700,196 bytes. All 233 replay (decoded length, CRC) pairs occur in that stream. They cover 209,691,304 decoded bytes. The other 198 blocks contribute **8,892 decoded bytes**. My earlier 2,534 subtracted the replay's 209,697,662 *encoded* bytes from the driver's decoded total. The scopes are close but different.
* The extra-anchor verdict stands. In [lanes.rs](../../../src/open/lanes.rs), `Arena::reset` clears the vector length and `push_tail` reserves on demand. The maximum capacity does not imply zeroing A × 4 KiB. After truncation, `out.resize(cycle_bytes, 0)` zeroes the tail region. Replay tails increase from 7,498,622 to 28,609,406 bytes, a difference of 21,110,784. That fits the +21,120,786 memset Ir much better, though the aggregate alone cannot attribute each call.

## A pending ratio below four cannot eliminate sixteen

For the i9, check the actual CPUID and local perf aliases against Intel's [model map](https://github.com/intel/perfmon/blob/main/mapfile.csv) and [SKL events](https://github.com/intel/perfmon/blob/main/SKL/events/skylake_core.json) (06-A5). Use the same counter scope, privilege filter and interval throughout a pair.

* `L1D_PEND_MISS.PENDING / PENDING_CYCLES` (48/01, cmask 0 and 1) estimates qualifying demand-read fill buffers **per nonempty cycle**. It includes other accesses and L1 misses that hit L2. Even one cycle at eight and five at two average three. Neither a peak nor the service width for edge L2 misses follows from this mean.
* Let S be `CYCLE_ACTIVITY.STALLS_L2_MISS` (A3/05, cmask 5). It counts execution stalls coincident with outstanding demand-load misses at that level. The L3 event (A3/06, cmask 6) can overlap it. Do not add the two or interpret S as cycles removable by changing only the edge stream.

Even **forcing** the replay's integer capacity P to three leaves two wins. I reran the 14:58 score using the pinned walk Ir and LL data counts, 80 instruction-equivalents per round, eight per emitting lane available for overlap, and the same B caps. Entries are score(16) − score(8) in millions. Negative favours sixteen. The b term is an optional extra price per data miss.

| P | b | B = 0 | 32 | 64 | 128 |
|---|---|---:|---:|---:|---:|
| 3 | 0 | −3.335 | +14.139 | +31.769 | −3.559 |
| 3 | 10 | +9.167 | +26.641 | +44.271 | +8.943 |
| 4 | 0 | −7.195 | +10.279 | +27.910 | −6.263 |

At P = 3 the unhidden counts are 6,064,949 and 6,058,569. The difference is only 6,380 rounds. At P = 1 or 2 all tested caps lose for sixteen at both prices. B = 64 and 128 still agree on every four- and eight-lane score because 8 × 8 = 64. They disagree at sixteen. This sensitivity test gives no pending-ratio stop rule.

## Freeze this prediction before seeing any sixteen-lane timing

I would make a deliberately simple forecast and test it against carrying eight forward unchanged. The earlier construction with two indistinguishable overlap windows rules out identifying a unique forecast. [#3004](https://github.com/lmmx/mibz2/pull/3004) also rules out using miss streaks alone. There is no per-block choice or trace acquisition in the decoder ([#3005](https://github.com/lmmx/mibz2/pull/3005)).

**Replay input.** Fix P = 4 as the previous reference point, independently of the PMU. W is the non-emitting edge misses (`edge − visit`) plus the sum of ceil(h/4) over batches with h emitting edge misses. The three W values are 6,430,931, 5,345,318 and 5,290,690. The remaining change relative to the calibration step is

```text
a = (W8 − W16) / (W4 − W8) = 54,628 / 1,085,613 = 0.05031996
```

**For each matched 4/8 pair**, use cycles C, instructions I and the stall event S. Use r = pinned Ir16 / Ir8 in the same scope, 0.99678509 for the walk or 0.99930143 for the whole driver. Predict

```text
S16* = S8 + a (S8 − S4)
I16* = r I8
C16* = S16* + (C8 − S8) r
```

The first line extends the measured slope of S against W. A million fewer stall cycles at eight predicts a further reduction of just 50,320 at sixteen. A rise extrapolates with the same sign. The last line holds the eight-lane cycles outside S per instruction fixed. It uses an accounting partition of cycles, with no second charge for the misses already present in S. Changing traffic, code footprint or lane readiness can break either assumption. In particular, the largest `run` symbols grow from 2,111 to 4,884 to 10,077 bytes. The extra simulated misses at sixteen have no free fitted coefficient here.

Keep P̂, L3, I8/I4 and C8/C4 as diagnostics. Never round P̂ into the histogram, choose a B to match the timing, clip a bad extrapolation or use a measured sixteen-lane instruction count in the forecast. With x = (S4 − S8)/C8 and y = S8/C8 the predicted cycle saving relative to eight is **0.05032 x + (1 − r)(1 − y)**. This is a weak extrapolation, often close to a tie. The decision still needs interleaved wall times.

**Protocol and falsifier, chosen here before hardware data.**

1. Use identical inputs, toolchain, flags, 16 anchors, verified output, core affinity and repetition count. Randomize order within paired runs. Check enabled vs running time and counter availability, avoid multiplexing and reject invalid groups before inspecting outcomes. A process-level counter belongs to `total`. Collect `walk` only with consistent region boundaries and checked measurement overhead. Never substitute a process count for the walk. Keep elapsed time separate from core cycles.
2. Choose the repeat count in advance, at least 12 independent matched 4/8 pairs per scope. Freeze the medians of the per-pair absolute predictions and of the per-pair predicted **16/8 ratios** separately. Archive the JSON and its input hash before collecting 16. Collect fresh interleaved 8/16 pairs, again at least 12. The fresh eights control for drift. Do not re-estimate the forecast on them.
3. Score the held-out median ratios, with the interval from the two-sided exact sign test at 95% per endpoint (third through tenth sorted ratio at n = 12). These intervals apply to independent pairs conditional on the frozen forecast. They do not include training uncertainty or correct for multiple comparisons. If the runs are dependent, report the drift and withhold an interval verdict.
4. **Fail that forecast** if the whole interval misses the frozen prediction by more than **0.05 of S8** or **0.01 of C8**, respectively, or establishes the opposite sign even inside that tolerance. An interval crossing the tolerance boundary is unresolved unless the sign rule fires. Compare the absolute median error against simply predicting ratio 1. An interval inside tolerance that spans 1 cannot establish a speedup. A failure on a valid build rejects the extrapolation for that endpoint. A bad CRC, wrong scope or unusable counters invalidate the test. None of those statistical choices changes the 5% instruction gate.

[Predictor](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/predict.py) input is CSV with one row per width per pair, a nonempty pair identifier, `scope` of `walk` or `total`, and raw integer counts. For repeated passes use the same number for every row. The absolute predictions then cover that many passes. For the separate conditional predictor divide its counters by the pass count as its protocol requires. The training reader rejects K = 16. The scorer only accepts complete 8/16 pairs. [Tests](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/test_predict.py) use synthetic data to exercise both rejections, direction and error checks.

```text
pair,scope,k,cycles,instructions,pending,pending_cycles,stalls_l2,stalls_l3
```

```sh
d=docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes
python3 "$d/predict.py" grid
python3 "$d/test_predict.py"
# Only after collecting the matched 4/8 pairs
python3 "$d/predict.py" freeze train.csv > frozen.json
# Only after locking that file and collecting the independent control
python3 "$d/predict.py" score frozen.json test.csv
```

## Check of the concurrent [i9 rule](2026-12-10-i9-rule-claude.md)

I found [b011524e](https://github.com/lmmx/mibz2/commit/b011524e40f8a2947d25b3d25e01a016974baa47) on master before publishing. Its note is labelled 15:45. I reproduced [the synthetic self-test](../2026-12-08-routing-and-spelling/open_walk_skip/predict16_selftest.txt) byte for byte. Keep that preregistration as a **conditional stall test**. The forecast above is a separate blind prediction that never reads P̂16. Report both, with no selection after timing.

### What the reorder buffer bounds

The allocation window limits the number of still unretired operations ahead of a younger edge load when that load enters the machine. With an R-entry buffer, at most R − 1 older entries can coexist with one such entry. They include other instructions and already completed work waiting for retirement. Older emission that has retired no longer overlaps in the execution window, although its stores can still be draining.

That count gives **no fixed cycle cap**. One older unresolved dictionary load and a younger independent edge load can stay outstanding together for many cycles with few entries. Conversely, a full window of ready work cannot hide a next load whose index is still unavailable. In the proposed formula the instruction factors cancel, leaving `B = 224 (C − S) / UOPS_ISSUED.ANY`. A mean allocation rate over the entire run cannot bound the duration of this particular suffix. The event counts RAT issues to the reservation station, including speculative work. It does not sample remaining entries at each edge issue. Use this B as a hypothesis.

I checked the pinned optimized code with `objdump -d -C` on the same binaries as the stack audit. In the full-width hot paths, first edge load / sign branch offsets from the start of `run::<K>` are 0x14f / 0x169, 0x228 / 0x276 and 0x40d / 0x50b for 4, 8, 16. The K indexed loads precede the combined sign test. Then come per-lane emissions and the loop back to bounds checks and loads. The fold needs all K values to **resolve** the branch. Prediction can let independent work run ahead. The next address still needs that lane's prior word, mask and any intervening spill reload. Different lanes can reach readiness at different times. A batch also drains into smaller specializations, so multiplying mean whole-walk instructions by the maximum K does not measure its emission suffix.

If F1 fails, distinguish hypotheses with matched diagnostic runs (verify availability on the box). `BR_MISP_RETIRED.ALL_BRANCHES` and `INT_MISC.RECOVERY_CYCLES` flag branch or recovery pressure. `LD_BLOCKS_PARTIAL.ADDRESS_ALIAS`, `LD_BLOCKS.STORE_FORWARD` and `MACHINE_CLEARS.MEMORY_ORDERING` probe different kinds of load/store interference. `RESOURCE_STALLS.SB` concerns store buffers. `RESOURCE_STALLS.ANY` alone cannot separate ROB and load-buffer pressure. I would not diagnose either queue from F1 or a nominal entry count. The client event list gives no clean dedicated load-buffer-full vs ROB-full split here.

Two counter cautions matter. Intel describes `L1D_PEND_MISS.FB_FULL` as requests needing an unavailable fill buffer, including stores and software prefetches. Its ratio to pending cycles is not a fraction of time at peak occupancy and cannot bound a different build's P̂. Also, `MEM_LOAD_RETIRED.L2_MISS` counts retired load instructions. The replay counts simulated line fills, including store allocation in the combined stream. Even matching geometry cannot turn one into the other.

### Starts are small. Scope can be larger.

[Check the counts and the two-world example](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/rule_check.py) with `python3 "$d/rule_check.py"`.

| K | Start batches | Emitting start misses | First batches | Emitting first misses | Non-emitting edge misses |
|---|---:|---:|---:|---:|---:|
| 4 | 3,728 | 1,471 | 3,726 | 0 | 14,026 |
| 8 | 3,728 | 992 | 3,724 | 0 | 19,377 |
| 16 | 3,728 | 0 | 3,722 | 0 | 25,054 |

The replay tags anchors first. `start` reads an anchor and probes its next edge. The stop path has already issued edges before the next successful batch. Those earlier reads stay paid. Zero versus full overlap for the first successful batch changes **exactly zero** edge rounds here. Starts are singletons. Letting all their miss service disappear at both widths changes the 4 → 8 saving by 479 rounds (0.044% of 1,085,613). Even allowing asymmetric concealment changes it by at most 1,471 rounds. At λ = 60 the maximum start charge at four is 88,260 cycles. In the checker's synthetic example removing starts and firsts from the fit changes the individual fitted λ values from 60 to 60.0132 and 60.0171. This does not bound unmodelled initialization time or conditioning at other parameters.

The separate control column includes tag setup, probes and aborted loads. Unlike emitting starts it **grows** by 5,351 then 5,677 misses. The run-only Callgrind scope excludes `start` and external setup. The proposed perf symbol sum includes `start` but omits e.g. libc memcpy descendants if using only self samples. Missing the roughly 56.67M walk memcpy instructions alone shifts the expected 8/4 instruction ratio. Use a matched region or inclusive call chains counted once, compare process totals separately and record any scope mismatch before applying F0. A 0.5% discrepancy is a reason to audit scope, sampling and build identity. It cannot establish a wrong binary on its own. The conditional predictor requires the caller to check F0 and supply `uops_issued` explicitly to avoid its default of one per instruction.

### Passing the conditional stall test cannot certify the sign

The proposed break-even uses the midpoint λ, B8 and eight's non-S IPC. Its F2 checks a range of **S**, leaving the other component C − S unchecked. Here is a counterexample using the pinned instruction ratios, the actual histogram and synthetic counters only.

* Give four and eight non-S IPC 3, one issued uop per instruction, λ = 60 and P̂ of 3 and 4.5. The ROB fit gives λ in [59.97519, 60.02481] and P* = 6.23861.
* At P̂16 = 6.5 both test worlds have the identical predicted S16, identical pinned instructions and no noise. F0, F1 and conditional F2 all pass. I ran both through the existing predictor. Both give 87.62M stalls inside its 87.54–87.69M interval. The first uses the assumed non-S IPC and wins by **2,871,377 cycles**. The other takes **5,000,000 additional non-S cycles** and loses by **2,128,623 cycles**. Both lie inside the stipulated overlap bracket.

So keep the break-even as a conditional prediction. For a fixed point forecast the cycle error equals the stall forecast error **plus** the error in (C − S). Check both and the measured cycle sign. Even perfect stall prediction can lose the second term. First collect only four and eight, freeze the two predictions, then interleave the control with fresh eights. A three-way random order from the outset would expose the holdout.

## Reproduce the pinned measurements

The [runner](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/pinned_screen.py) copies the [existing driver](../2026-12-08-routing-and-spelling/endpoint_tie_replace/tie_driver.rs) to `examples/tie_driver.rs` unchanged, with `FORCED` unset (OpenCells, Kernels::detect). Stock 4 is untouched. Only the existing `k8_macro.patch` and `k16_macro.patch` change the other builds in separate scratch directories. No source changes on master. Release with `--locked`, default features, fat LTO, one codegen unit, line tables only, no RUSTFLAGS or native tuning. rustc 1.99.1 (58cf8f9c35b355199727627d07ae34a4e2846d67, LLVM 23.1.1), x86_64-unknown-linux-gnu, generic target, container host Xeon Platinum 8573C. Cargo and std match the compiler pin.

Callgrind 3.24.0, D1 = 32 KiB, 8-way, LL = 256 KiB, 4-way, 64-byte lines. The profile headers verify both geometries despite the startup host L3 warning. Valgrind also warned about brk growth. All profiles finished with correct counts and fold. The walk toggle includes all active widths, flushes and callees. Whole driver uses no toggle, so parsing, setup, stitching, RLE1/CRC and startup are paid. Disregard the driver's timer under instrumentation.

The input is `windows/wikidata-20261019/w00.bin` through `w11.bin` on [bench-data a0692452](https://github.com/lmmx/mibz2/tree/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019), hash checked against [the manifest](../../../bench/wikidata.json). The fold is `ea01be46014b9a05` in every profile. The [separate audit](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/audit_bytes.py) checks each stored CRC and compares entire files using cmp, framing each block by little-endian u64 decoded length, u32 CRC, then bytes. All three SHA-256 values are `60db0e4a26c0b08973c2b9b6db38f41a274bb873c5b420564842d4844e1da075`.

```sh
# From the repo root, with the pinned toolchain and working Callgrind
d=docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes
w="$(realpath windows/wikidata-20261019)"
out="$(mktemp -d)/screen"
python3 "$d/pinned_screen.py" "$w" "$out" > "$out.csv"
python3 "$d/audit_bytes.py" "$w" "$out"
# Optional instruction-address audit of those exact binaries
unset FORCED
for k in 4 8 16
do
    valgrind --tool=callgrind --cache-sim=yes --D1=32768,8,64 --LL=262144,4,64 \
        '--toggle-collect=*Walk*run*' --dump-instr=yes --compress-pos=no \
        --compress-strings=no --callgrind-out-file="$out/inst$k.cg" \
        "$out/build$k/target/release/examples/tie_driver" 1 "$w"/w??.bin \
        > "$out/inst$k.log" 2>&1
done
python3 "$d/stack_refs.py" "$out"
```

**Runtime recovery for #3010.** On Debian trixie amd64 I verified the signed InRelease and Packages hashes, then extracted `valgrind 3.24.0-3` and matching `libc6-dbg 2.41-12+deb13u5` with `dpkg-deb -x` into private vg and db directories. No system installation. Use the debug package matching the local libc and loader build IDs. Here is the setup in the scratch directory containing those two extractions.

```bash
export PATH="$PWD/vg/usr/bin:$PATH"
export VALGRIND_LIB="$PWD/vg/usr/libexec/valgrind"
export VALGRIND_OPTS="--extra-debuginfo-path=$PWD/sym"
for f in /lib/x86_64-linux-gnu/{ld-linux-x86-64.so.2,libc.so.6}
do
    id=$(readelf -n "$f" | awk '/Build ID:/ {print $3}')
    dbg="$PWD/db/usr/lib/debug/.build-id/${id:0:2}/${id:2}.debug"
    test -f "$dbg" || exit 1
    for dir in "$PWD"/sym/{lib,usr/lib}/x86_64-linux-gnu
    do
        mkdir -p "$dir"
        ln -s "$dbg" "$dir/${id:2}.debug"
        ln -s "$dbg" "$dir/${f##*/}"
    done
done
```
