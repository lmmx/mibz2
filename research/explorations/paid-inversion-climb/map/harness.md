# Map: timing harnesses (whole call and kernel level) for paid-inversion-climb

Mapping worker report, 24 Dec 2026, pin origin/master `10ffe9de12b6`. Scope: the best existing local
(VM) harnesses for (a) whole-call fresh `decode_parallel` timing and (b) stage-kernel timing on
captured per-block inputs, their pitfalls, and the exact harness this campaign should use. **No timing
benchmark was run.** What was run: build checks, exactness smoke runs (single passes, `nice -n 19`,
not evidence), `cut`/libbzip2 SHA checks and an objdump branch census. Every number below names its
source; "smoke" marks numbers from these checks, which decide nothing.

## 0. Verdict

1. **Whole call: use the frozen campaign harness `harness/` unchanged** (`stage.py`, `build.sh`,
   `pic_call.rs`, `screen.py`; frozen 24 Dec, README "Frozen before round 1"). It already meets rule 5
   (README.md:63-66): separate staged binaries of origin/master and of master+body, the production
   direct route forced at 4 workers (`attempt_budget`), one fresh process per call (first-call
   semantics, fresh demand-zero output), A/A copy, random order per round with fixed seeds, x4 and the
   held-out slice, default and JCC-32B. It is the best of the 9 whole-call harnesses surveyed (section 2).
   Six operational risks need checks it does not make itself (section 3.2); the largest is the frozen
   VOID window: at 12 rounds and this VM's per-call noise (sd(log) 3-7%) an A/A point lands outside
   [0.985, 1.015] in 8-46% of cells (section 3.3; the prior record suggests the low end), so expect re-runs.
2. **Kernel level: no existing harness was adequate; a new one is built, staged and smoke-checked:**
   `map/harness-kit/kernel_patch.py` (a PATCH.py for the frozen `stage.py`) plus `kernel/`. It captures,
   from the shipped direct route, the input of every program block's `try_program` (run records, `n`,
   primary row, stored CRC, output length), then replays the **shipped production code itself** (not a
   copy) against a candidate in three suffix tiers: R = `Runs -> Output` (construction + chase +
   spelling + CRC), L = `Links -> Output` (chase + spelling + CRC), T = `Tour -> Output` (spelling +
   CRC), every pass into a fresh `mmap`ped output, A/A arm, every block's stored CRC and a whole-output
   hash checked. Stages through the frozen `stage.py` and builds (29.6 s, one layout, both examples;
   the same sources built in both layouts via `stage_tree.sh`); smoke-exact on x1, x4, dev, held-out
   and distinct-1200.
3. An optional whole-call v2 kit (`harness-kit/fresh_call.rs`, `paired_calls.py`, `stage_tree.sh`) is
   build-checked and smoke-checked. It adds what the frozen harness lacks (inherited
   `PR_SET_THP_DISABLE`, a busy gate, a discarded warm-up round, a balanced rotation, THP sysfs state
   in every row, full-output hash, CPU from `getrusage`). Adopting it would be a new harness version
   needing its own A/A record (harness/README.md: "a change is a new harness version").

## 1. Facts every harness on this VM must respect

| # | fact | evidence |
|---|---|---|
| F1 | `decode_parallel` cannot reach the direct route on this VM: `whole_output_workers_here` needs `threads >= from_cores(DIRECT_FROM_CORES = 8)` and `shared_cores` (`logical >= 2*phys`). 4 vCPU, 1 thread a core. `ab`'s `mibz2-whole` arm (`decode_parallel` via `whole()`) therefore times the stream route here, `+general` included. | src/parallel.rs:3611, 3684-3692, 3926-3928; examples/ab.rs:1388, 1757, 2149 |
| F2 | Two equivalent forced entries: `placed::contiguous::budget::attempt_budget(data, w, MAX_OUTPUT)` (frozen `pic_direct`; `None` on refusal) and public `placed::contiguous::decode_direct_within(data, w, usize::MAX, usize::MAX)` (`(out, fell_back)`, falls back to `decode_parallel_shaped`). `MAX_OUTPUT` = 1 GiB: x4 838.8 MB and held-out 900.9 MB fit. | budget.rs:54, 78-90, 242-256; contiguous.rs:29, 32 |
| F3 | The direct route runs different construction kernels from 1T `decode`: `try_program` sets `rle_meta.enabled` (open.rs:3599), which disables retained ranks (`try_rank`, open.rs:938) and the fused path (open.rs:980). Harnesses driven by 1T `decode` (synth `body/pair.rs`, "meta false" in results/body-timing-vm.txt:3; kernel_bench `tour.dump`) time code the objective does not run. | src/open.rs:938, 980, 3580-3617 |
| F4 | In the direct route a block's Plan and Finish are separate jobs: the planned `Buffer` (program + page tape) is parked and any worker finishes it once earlier lengths are known, so spelling reads a tape written earlier, usually by another core. | contiguous.rs:339-367 (`fn worker`: `Work::Plan`, `Work::Finish` at :358) |
| F5 | Fresh output: production allocates with `demand_zero::try_zeroed` (`alloc_zeroed`, an mmap above glibc's threshold). Whole outputs (> 32 MiB, glibc's dynamic-threshold ceiling) are always fresh. Block-sized or subsampled in-process buffers are not: **smoke**, `vec![0u8; 26,999,025]` per pass in `hole_replay` v1: passes 1-2 took 7,707/7,729 faults and finish 18.1-19.0 ms; from pass 3 on 0-1,092 faults and finish 10.1-11.0 ms (~43% of a fresh finish was first touch). Fixed with an explicit `mmap`/`munmap` per pass: every pass then took 6,592 faults (= 26,999,025/4,096) and the three arms agreed. | scratch smoke rows (section 4.6); src/demand_zero.rs |
| F6 | Page size is machine state. This VM boots with `hugepages-16kB/enabled = always` (16 KiB folios: ~58,000 faults for x4, ~380 ms; research/composition-probes/local-finish-schedule/RULE.md:28); the principal set it to `never` at 15:10:53 (sysfs mtime) per harness/README.md "4 KiB output pages" (211k faults, ~440 ms). Now: `thp=madvise defrag=madvise 16kB..1024kB=never 2048kB=inherit`. **Smoke**, x4 at 2 workers: 207,724 faults with THP allowed, 207,570 under `PR_SET_THP_DISABLE` (both 4 KiB now). `PR_SET_THP_DISABLE` (prctl 41) is inherited by children and also disables mTHP: it makes a run independent of the sysfs knob (local-finish-schedule/paired.py:6, output-page-install/page_install.rs:36). The i9 takes ~205-219k faults for x4 (RULE.md:28-29). | sysfs; scratch smoke |
| F7 | JCC-32B: `-C llvm-args=-x86-branches-within-32B-boundaries` (bench/jcc_aligned.py, first-call-output-memory/PREDICTIONS.md:10) and `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp` (frozen build.sh; frontier/DECODER.md:54) build **byte-identical** binaries under rustc 1.99.1 (fresh_call SHA `573083720e65...`, both spellings). Census (`jcc_aligned.inspect_binary`): default build 2,282 of 17,386 `mibz2::` branches cross or end on a 32 B boundary, JCC build 0; `.text` 908,406 -> 939,686 B (+3.4%). Alignment alone moved unchanged code -8.5% (762.77 -> 698.18 ms, W=4) and reversed apparent wins (deferred-tour-writer-cost/README.md:19-20). | objdump census; build SHAs |
| F8 | VM per-call noise is large. owned-huge-first-touch A/A (P2/P, 16 rounds, one process a call) over 8 cells: points 0.9917-1.0103, sd(log ratio) 2.96-7.13%, intervals +/-1.5-3.7% (results/*.jsonl, recomputed). chunk-congruent-placement: tape-arm A/A 1.001 [0.990, 1.012] over 160 rounds (README.md:87). local-finish-schedule A/A 1.005 (README.md:50-51). A fixed rotation biased per-block kernel A/A copies by up to 20%; random order brought them within 1.5% (chase-prefetch-under-spelling/README.md:16, 52). | as cited |
| F9 | VM to i9 transfer: compute (W) levers ~0.45x (0.20-0.47x), scanner ~1.0x, MLP/latency-hiding 1.37x default / 1.85x JCC (frontier/DECODER.md:64-65). Kernel loops: VM 0.6891 vs i9 0.7154 (elim V3), spell P6 0.8139 vs 0.8621, P7 0.8313 vs 0.9327 (i9-kernel-bench/README.md:64 and table). A loop result is an upper bound: V6 cut its kernel 27-29%, the in-context port gave back 85%, 1T moved 0.26% (i9-kernel-bench/README.md:16-27). | as cited |
| F10 | Clocks: a process CPU clock read while other threads run can be stale by one tick (4 ms, CONFIG_HZ=250) per running thread; read it only when all workers are joined at both ends (process-clock-staleness/README.md:3, 7). `pic_call` and `fresh_call` both read before the call and after its threads joined. | as cited |
| F11 | A serial hash costs ~37 ms per 210 MB on this VM type (~5.7 GB/s): keep it outside the timer (docs/notebook/2026-12-14-whole-output-timing-fidelity.md:3). Both `pic_call` (sampled FNV) and `fresh_call` (4-lane full hash) do. | as cited |
| F12 | VM sessions differ: L3 38.5 MiB (first-call-output-memory), 260 MiB (owned-huge-first-touch, chunk-congruent, local-finish-schedule), 504 MiB (wide-lane-chase, this session: Xeon 2.30 GHz, 48 KiB L1d, 2 MiB L2 a core). Compare only within a session, paired. This VM's 2 MiB L2 holds what misses the i9's 256 KiB L2: chase-like latency-bound work looks cheap here (harness/README.md "Machine contract"). | lscpu; cited READMEs |

Corpora (SHA-256 checked or recomputed here):

| corpus | role | blocks (programs) | decoded bytes | decoded SHA-256 / source |
|---|---|---|---|---|
| corpora/wikidata-x4.bz2 (`0b820d14...`) | objective | 1,724 (932 = 4 x 233; 8 RLE plans, 784 literal copies) | 838,800,784 | `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf` (docs/notebook/2026-11-28-post-a3-u8-composed-e2e-preview.md:19; smoke re-hash matched) |
| corpora/pic-distinct-heldout.bz2 | held-out (frozen) | 1,110 = blocks 2,422..3,532 (1,001 programs, `hole_replay` capture) | 900,900,000 | harness/README.md |
| corpora/pic-distinct-dev.bz2 | development | 401 = blocks 0..400 (308 programs) | 294,300,000 | harness/README.md |
| corpora/wikidata.bz2 (`82f65ace...`) | development (pricer's x1) | 431 (233) | 209,700,196 | bench/wikidata.json |
| wikidata-distinct-1200.bz2 (`7a5e6d1c...`, 84,721,824 B) | prior campaigns' held-out | 1,200 (927; 24 RLE plans, 249 literal) | 853,199,974 | `2589f0ac807a867e56549c4375d1d47f3eaab687cb97555e28bc77322f5021ee` (libbzip2 `bzip2 -dc`, 24.7 s, = fresh_call jcc32 output) |

`examples/cut corpora/wikidata-distinct.bz2 OUT 1200` reproduces distinct-1200 byte for byte (SHA above;
2.0 s), the file the earlier r2/i9 recipes built from four chunks (research/whole-output-provisioning/
r2/run.sh:53-56). **Do not use distinct-1200 as held-out in this campaign:** it is blocks 0..1199 and
contains the dev slice (0..400). Block shape differs by corpus: x1 Open blocks have m/n 0.10..0.22
(mean 0.127), distinct 0.17..0.26 (captures/README.md); smoke records/n: x1 sample 0.079, distinct
sample 0.134, dev sample 0.145 (`hole_replay` headers). Program counts per block-kind are from
explorations/first-call-output-memory/results/decomp.jsonl:53 (d1200) and the D3 x4 row.

## 2. Inventory of existing harnesses

### 2a. Whole call

| harness | measures | fresh output | pairing / order | rounds | statistic | JCC | time | pitfalls | on 10ffe9de |
|---|---|---|---|---|---|---|---|---|---|
| **harness/** (campaign, frozen) `stage.py` + `build.sh` + `pic_call.rs` + `screen.py` | one `pic_direct` (= `attempt_budget`) call, 4 workers, wall, process CPU (`CLOCK_PROCESS_CPUTIME_ID`), faults, RSS, sampled hash | one fresh process a call; drop after timer | ref, ref2 (A/A), cand; random order per round, fixed seeds 101/102/201/202 | 12 | geo mean of per-round ratios, t interval (T95 keyed by rounds = df n-1), median ratio, wins | build.sh `jcc32` (DECODER.md:54 flags) | ~20 s x4 cell, ~30 s held-out cell (est., section 3.3) | no busy gate, no warm-up, THP by sysfs only, sampled hash | yes (staged here) |
| local-finish-schedule `stage.sh` + `entry.rs` + `one_call.rs` + `paired.py` | `attempt_budget` at W, call ms, user+sys, faults, free ms, 64-bit hash | fresh process a call; `--4k` = inherited `PR_SET_THP_DISABLE` (paired.py:6) | base, aa, cand; rotation r%3, reversed odd rounds (paired.py:12-13) | 45-160 pairs | bootstrap 95% (4000 resamples) of mean log ratio (paired.py:21); first and later calls separately | none | x4 call 443 ms at 4 workers (README.md:28) | 16 KiB folios (RULE.md:28) | candidate.patch applies |
| owned-huge-first-touch `stage.py` + `owned.rs` + `screen.py` | `direct_at` (= `attempt_budget`), one call a process, rusage, free | fresh process; arm P `MADV_NOHUGEPAGE` | rotated r % arms, reversed odd rounds (screen.py:17) | 16 | geo mean, t (screen.py:12) | jcc32 cells | x4 P 387.7 ms, d1200 575.0 ms (medians, default) | STOP on fragmented memory (README.md:8, 55) | pin da34a725 |
| first-call-output-memory `run_kernels.py` + `kernel_probe.rs` | one staged binary a build with arms; call, drop, rusage, smaps THP | fresh subprocess per (arm, corpus, round) | rotated | 7 (x4, d1200), 5 small | geo mean, t (T_CRIT_95 table) | `-x86-branches-within-32B-boundaries` (PREDICTIONS.md:10) | D0_fresh x4 668 ms / 671 ms jcc at 4 workers (38.5 MiB-L3 VM) | different VM type | pin 4d84d944 |
| deferred-tour-writer-cost `run_bench.py` + `dtwc.rs` | `attempt_budget`, x4 built in memory from copies | fresh process a call; one untimed warm-up per arm | cyclic r % arms | 9 | geo mean, t df=8 | `-x86-align-branch-boundary=32 ...` | W=4 Q 762.77 / 698.18 ms | JCC reverses wins (README.md:19-20) | old pin |
| chunk-congruent-placement `probe/routes.rs` | in-process: fresh = `decode_direct_within`, kept = `try_decode_into`, fused reader | in-process; 210 MB outputs are fresh mmaps, but not first calls | rotation (j+r)%3; round 0 discarded | 40-160 | geo mean, 2.05 sd/sqrt(n) (score.py) | no | x1 fresh 92.9 / kept 81.7 ms | in-process | routes.rs uses public entries (not built here); arms.patch fails (open.rs:774) |
| examples/large_output.rs | `decode_direct_within` 4 arms (refuse, grow, estimate, stream) | in-process | `(i + round) % 4` | arg | medians | no | - | in-process | yes |
| examples/ab.rs | `decode_parallel` and other decoders, many options (`--settle`, `--spread`, `--pin`, `--max-busy`, `--prespin-ms`), `ARM@EXE` for other builds | one process a run | `arm_order` rotate + reverse each cycle (ab.rs:4217) | `--rounds` | `ratio_ci`: geo mean, t95 table (ab.rs:4230-4252) | via `ARM@EXE` | - | not the direct route on this VM (F1); hash inside `wall` (F11) | yes |
| decode-parallel-prefault-output | i9 recipe via ab.rs (`--settle 2 --spread --prespin-ms 100`) | - | 2 batches x 8, 1 warm-up a batch | 16 | geo_ci | - | i9 only | not a VM harness | - |

### 2b. Stage / kernel level

| harness | input capture | kernel run | fresh output | order | rounds / stat | status on 10ffe9de |
|---|---|---|---|---|---|---|
| synth-operation-holes `body/pair.rs` + `stage.py` | none: live in-worker pairing via `before()`/`after()` hooks around `induced_out_scratch_flat_with` (pair.rs:37-58) | shipped and body in the same live decode, order `(block+round)%2` | n/a (construction body) | alternating | 15 rounds, median ratio [min, max] (pair.rs:115) | stages cleanly; drives **1T `decode`** (pair.rs:101, "meta false"): not the direct route (F3) |
| synth `census/twinscreen.rs` | reconstructs links/codes independently from LF and strips | copied kernels | n/a | `(i+round)%2`, round 0 discarded | median, [k/6, k-1-k/6] | builds; not shipped buffers |
| chase-prefetch-under-spelling `capture.patch` + `probe/` | `Program::capture` after `edited_length`, before `record`: m, root, bits, links, edited dictionary, `end` (no `n`, no rle_meta), every CAP_EVERY-th program | copied AVX2 kernels | **no**: reused 2,000,000 B `out` | random order per block pair; control2 A/A | 45 rounds; natural L12 1.208 [1.099, 1.314], control2 0.985 | capture.patch applies (driver `decode_whole(&d,1,1)`, direct route) |
| bench/kernel_bench `dumps.py` + `score.py` + `counters.py`, i9-kernel-bench | `prog.dump` at `Program::emit` (post-chase tape, segments, next_page, dictionary) via `attempt_budget(data, 4, MAX_OUTPUT)`; `tour.dump` via 1T decode; `elim.dump` at pin ebe048ea | verbatim copies vs variants | **no** (reused dst) | 15 interleaved rotated rounds | paired median vs verbatim copy | prog anchor matches 1 (program.rs:140); tour anchor matches **2** (dumps.py replaces the first: ambiguous); dumps.py makes a `git worktree` in the repository |
| hot-loop-chain-spelling `spell-screen` | prog/tour dumps | verbatim P0/T0 copies + variants, 233 blocks | **no** (reused ref_dst/cand_dst) | rotated | 15 rounds, paired median | runs from dumps; settle-crc capture.patch fails (out_tail_tour.rs:1172) |
| two-cursor-same-table-scan | test-only thread_local PROBE of Huffman state | in-tree test | scratch | rotated | 21 rounds, ratio of medians | patch fails (block.rs:424) |
| cost-map `patch_wt.py` + `cost_driver.rs`; stage-counters-i9 `patch.py`; v6-in-context `stage_patch.py` | in-context stage brackets (1T or v0.5.33) | in-context | n/a | - | - | all fail on master ("anchor ... matched 0 times") |
| captures/ (campaign) | 16 dev blocks: L column + MTF symbols, derived psi/strips/tour (captures/README.md) | Python pricing only | n/a | - | - | for build-free pricing, not timing |

None of 2b replays the shipped direct-route code on captured inputs with fresh output: the copied-kernel
harnesses write warm reused buffers, the in-context ones run 1T `decode` or fail to apply.

## 3. Whole-call harness for the campaign

### 3.1 Commands (frozen harness; `P=research/explorations/paid-inversion-climb`, run from the repo root)

```sh
# preflight, every session (harness/README.md "Check it before every timing session")
cat /sys/kernel/mm/transparent_hugepage/hugepages-16kB/enabled   # must read [never]
uptime; ps -eo pcpu,args --sort=-pcpu | head -5                   # nothing else running: no worker builds/smokes
A=/home/user/scratch/pic/arms/Rnn
python3 $P/harness/stage.py origin/master $A/ref                  # best current implementation
python3 $P/harness/stage.py origin/master $A/cand $P/rounds/Rnn/body.py
for L in default jcc32; do $P/harness/build.sh $A/ref $L; $P/harness/build.sh $A/cand $L; done
for L in default jcc32; do
  s=$([ $L = default ] && echo 101 || echo 102)
  python3 $P/harness/screen.py --file corpora/wikidata-x4.bz2 --workers 4 --rounds 12 --seed $s \
    --raw $A/x4-$L.jsonl --expect-len 838800784 \
    ref=$A/ref/pic_call-$L ref2=$A/ref/pic_call-$L cand=$A/cand/pic_call-$L
  s=$([ $L = default ] && echo 201 || echo 202)
  python3 $P/harness/screen.py --file corpora/pic-distinct-heldout.bz2 --workers 4 --rounds 12 --seed $s \
    --raw $A/heldout-$L.jsonl --expect-len 900900000 \
    ref=$A/ref/pic_call-$L ref2=$A/ref/pic_call-$L cand=$A/cand/pic_call-$L
done
```

Same process or separate binaries: **separate binaries, one fresh process per call**. In-process repeats
are not first calls: chunk-congruent's in-process fresh/kept 1.162 [1.138, 1.186] (README.md:17) and
local-finish-schedule's separate first/later-call verdicts show the allocator and cache state of a
reused process moves the result by more than the bar. Exactness is the exactness suite's job
(harness/README.md); the timer refuses only different lengths or sampled hashes.

### 3.2 Checks the frozen harness does not make (do them around it; none changes it)

1. **Page mode per row.** `pic_call` reports `flt`. Accept a cell only if every row's `flt` is in the
   4 KiB band (x4 ~207-211k at 4 workers; 16 KiB folios give ~58k). The sysfs switch is global and was
   rewritten mid-session once already (F6).
2. **Idle machine.** `screen.py` has no busy gate. Workflow workers (builds, smokes like these) share
   the 4 vCPUs. Record `/proc/loadavg` before and after each cell; the principal times only while no
   worker is running. `paired_calls.py` shows a gate (`/proc/stat` busy CPUs <= 0.3 over 0.5 s,
   recorded per row) if a v2 is wanted.
3. **First rounds.** No discarded warm-up. The first process after a build pages in the binary and
   the first large allocations of a session may take never-touched guest memory (Firecracker). Random
   order spreads that over arms but it inflates sd. Run one untimed `pic_call` per arm per corpus
   before the cell (outside `screen.py`, not recorded) to start warm.
4. **Order balance.** Random order with 12 rounds and 3 arms does not balance positions (ab.rs's
   rotate-and-reverse does over 6 rounds). Check the `order` column in the raw rows; a position
   effect appears as `ref2` drift.
5. **Hash coverage.** `pic_call` hashes every 4,093rd byte and the last 64. Before a handoff run the
   exactness suite and one full SHA-256 per corpus and layout: x4 `02949df2...`, held-out by libbzip2
   (`bzip2 -dc corpora/pic-distinct-heldout.bz2 | sha256sum`, ~26 s single-thread, measured 24.7 s for
   853 MB d1200). `fresh_call F 4 1 --stdout | sha256sum` gives the staged arm's SHA untimed.
6. **Kernel-patched copies are never whole-call timed.** `kernel_patch.py` adds a hook in
   `Decoder::plan` (section 4); stage whole-call arms without it.

### 3.3 Expected run times and decision statistics

- Builds (measured here, `nice -n 10`, `-j3`): first full build of a layout ~35-45 s
  (`stage_tree.sh`, both layouts, cdylib included: 1 m 24 s wall); the frozen rlib-only copy built
  `pic_call` + `hole_replay` in one layout in 29.6 s. Per round: 2 copies x 2 layouts ~2-3 min serial.
- Calls at 4 workers, 4 KiB pages: x4 ~440 ms (harness/README.md); held-out ~1.5-1.6x x4 by block
  shape (owned d1200/x4 = 575.0/387.7 = 1.48; first-call d1200/x4 = 1,101.9/668.0 = 1.65), i.e.
  ~650-720 ms. Per process add ~0.1 s (input read from page cache, sampled hash, drop ~30-35 ms
  (`free_ms` smoke 30.2-35.5 ms), exec). Cell = 3 arms x 12 rounds = 36 calls: x4 ~20 s, held-out
  ~30 s; the four cells ~1.7-2 min plus warm-ups. Smoke (2 workers, contended, not evidence): x4
  717.7-723.4 ms, d1200 1,345.5 ms.
- Decision: the frozen rule (harness/README.md "Verdict"): QUALIFY iff upper 95% <= 0.970 on x4 in
  both layouts, point <= 0.980 on held-out in both, every A/A point in [0.985, 1.015]; SMALL GAIN;
  STOP; VOID if an A/A point is outside (rerun once). Statistic: geometric mean of per-round
  cand/ref ratios, t interval on log ratios (T95[12] = 2.201 = df 11).
- **Power and VOID risk (computed from F8):** with per-round sd(log) = s, the 12-round half-width is
  2.201 s/sqrt(12) = 0.635 s and the A/A point's own sd is s/3.46. s = 3%: half-width +/-1.9%, P(A/A
  point outside +/-1.5%) = 8% per cell, ~30% for any of 4 cells; s = 5%: +/-3.2%, 30% per cell; s =
  7%: +/-4.4%, 45% per cell. The owned-huge-first-touch record (s 2.96-7.13%, n = 16) had all 8 A/A
  points inside +/-1.5%, so the realised risk was at the low end. QUALIFY needs upper <= 0.970 on x4:
  a true VM ratio of ~0.951 (s = 3%) or ~0.938 (s = 5%) clears it half the time, ~0.937 or ~0.914 95%
  of the time. Compute s from the first session's raw rows (`log(ms_ref2/ms_ref)` per round) and
  state it with every verdict; a body whose VM ceiling is above ~0.94 will not QUALIFY in one session.
- VM ratios are i9 forecasts (F9): compute levers transfer at ~0.45x, MLP levers above 1x; a VM
  0.95 on a construction (compute) body forecasts ~0.98 on the i9.

### 3.4 Optional v2 kit (build- and smoke-checked)

`map/harness-kit/stage_tree.sh REV OUT [PATCH.diff|PATCH.py ...]` (copy in OUT/src, both layouts,
SHA record; `rustc -V` taken inside the tree: outside it the default toolchain answers 1.97.0, not
the pinned 1.99.1 that built the binaries), `fresh_call.rs` (child: `decode_direct_within(.., 4,
usize::MAX, usize::MAX)`, asserts no fallback, `getrusage` user/sys/minflt/majflt/csw/maxrss,
`THP_enabled` from /proc/self/status, full 4-lane hash and `free_ms` outside the timer, `--stdout`
for an untimed SHA), `paired_calls.py OUT FILE WORKERS ROUNDS ref=EXE aa=EXE cand=EXE [--vm-pages]
[--warmup 1] [--max-busy 0.3]` (inherited `PR_SET_THP_DISABLE` by default, busy gate, THP sysfs
string per row with a warning if it changes, ab.rs `arm_order`, all hashes equal and no fallback
asserted, wall and CPU ratios via bench/mtf_fold.py `paired_ratio_ci`, sd(log) and wins). Built
SHAs at 10ffe9de: fresh_call default `ef5610c5...`, jcc32 `57308372...` (header comments of
fresh_call.rs and paired_calls.py were edited after the build; no code changed). Smoke (x1, 2 workers, 2
rounds, nice 19): 6 rows, one hash, `thp_enabled` 0 in children, 53.8k faults. Use 18 or 24 rounds
with 3 arms (multiples of 6 balance positions exactly).

## 4. Kernel-level harness (new): `hole_replay`

### 4.1 What it times

Capture point: `Decoder::plan`'s `try_program` call (contiguous.rs:150-162 at 10ffe9de). For every
block the shipped decoder turns into a program (n >= 65,536 and accepted), `note()` keeps
`Runs::records()` (u16 `byte << 8 | run`), `n`, the primary row, the stream's stored block CRC and the
output length. One worker decodes the whole stream once through the public direct entry, so capture
order is block order. Programs: x1 233, x4 932, dev 308, held-out 1,001, d1200 927 (smoke headers;
x4/d1200 equal decomp.jsonl's `n_program`). Capture time (smoke): x1 0.42-0.44 s, dev 1.01 s, x4
1.67 s, d1200 2.18 s, held-out 2.76 s. Inputs live in memory: no files, nothing to version.

Replay: `Shipped` is the shipped code path, not a copy: `construct` = `try_program` up to
`plan.capture` (entry checks `OpenCells::cap`, `lazy_counts_admit`, `within_cap`, `rle_meta.enabled`,
`construct_capped::<true, true>`; the same 20 lines of glue, line for line), `chase` =
`Program::capture` (RLE1 `edited_length` + `Arena::chase_pages`), `finish` = `Program::finish` (spelling
per page, CRC every 32 KiB tile, first touch of the destination). Tiers time a suffix:

| tier | timed | untimed before it | hole | pricer stages (x1 CPU ms, 10t_direct, README.md stage table) | share of 352.7 |
|---|---|---|---|---|---|
| R | construct + chase + finish | nothing | `Runs -> Output` | Pass1 34.5 + arena 9.8 + eliminate 32.7 + seal 10.8 + wire 13.3 + chase 42.6 + spell+check 127.8 = 271.5 | 77.0% |
| L | chase + finish | construct (the block's, just before) | `Links -> Output` | 170.4 | 48.3% |
| T | finish | construct + chase | `Tour -> Output` | 127.8 | 36.2% |

Each block's finish runs D plans after its own (`--depth`, default 4; D = 1 is immediate), mirroring F4,
so spelling reads a tape that is no longer in L1/L2 of a 2 MiB-L2 core. Each pass writes one fresh
private anonymous mapping holding all the blocks' outputs back to back (faulted by the arm's own
stores, `munmap`ped after the pass, outside the timers; F5), and the replay calls
`PR_SET_THP_DISABLE` first (4 KiB faults) unless `--vm-pages`. Arms: `shipped`, `aa` (a second
`Shipped`, the A/A control) and `cand` (`hole_replay::candidate::Candidate`, the shipped type in the
template). Order: ab.rs `arm_order` (rotate, reverse every other cycle); round 0..W-1 untimed
(`--warmup`, default 1). Per pass: timed ms (sum of per-block `Instant` brackets, plan and finish
parts separately), pass wall, faults, output hash, failures. The run stops if any block's finish
returns a CRC other than the stored one, any plan returns another length, or any arm's output hash
differs from the first pass's.

### 4.2 Candidate interface

A round's candidate is a PATCH.py applied after `kernel_patch.py` that rewrites
`src/open/hole_replay/candidate.rs` with a type implementing

```rust
pub trait Hole: Default {
    type Slot: Default;                                                       // what a planned block keeps
    fn construct(&mut self, b: &Block, s: &mut Self::Slot) -> Option<()>;     // Runs -> Links (+ RLE1 metadata)
    fn chase(&mut self, b: &Block, s: &mut Self::Slot) -> Option<usize>;      // Links -> tour, returns length
    fn finish(&mut self, s: &Self::Slot, dst: &mut [u8]) -> Option<u32>;     // tour -> bytes + CRC
}
```

`harness-kit/kernel/candidate_wrapper.rs` is a worked, compile-checked example: a distinct type wrapping
`Shipped`, reading the links (`inner.inv.open.edges[..m]`), dictionary (`inline16`, `lens`,
`spelling`), `rle_meta` and `built = (m, root, bits)` (descendants of `open` see its private fields).
`Program`'s fields are private to `out_tail_tour::program`: a Tour-level body adds accessors there.
Tier rule (no free intermediates): in L the candidate's `construct` must be the shipped one; in T both
`construct` and `chase`; otherwise only tier R is a valid comparison. A body that needs more from
construction than the shipped one produces is an R-tier body and pays for it.

### 4.3 Commands

```sh
P=research/explorations/paid-inversion-climb; K=/home/user/scratch/pic/kernel/Rnn
python3 $P/harness/stage.py origin/master $K/ref $P/map/harness-kit/kernel_patch.py          # template: cand = shipped
python3 $P/harness/stage.py origin/master $K/cand $P/map/harness-kit/kernel_patch.py $P/rounds/Rnn/cand_kernel.py
for C in ref cand; do for L in default jcc32; do
  F=$([ $L = jcc32 ] && echo "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp")
  (cd $K/$C && RUSTFLAGS="$F" CARGO_TARGET_DIR=/home/user/scratch/pic/target-$L \
     flock /home/user/scratch/pic/target-$L.lock cargo build -q --release --example hole_replay \
   && cp /home/user/scratch/pic/target-$L/release/examples/hole_replay $K/$C/hole_replay-$L)
done; done
# A/A sanity of the harness itself (template copy; all three arms are the shipped code):
$K/ref/hole_replay-default corpora/wikidata.bz2 L 18 > $K/aa-x1-L-default.out   # JSON lines, then '#' summary
# screen: development blocks, then held-out, both layouts, the tier the body claims
for L in default jcc32; do
  $K/cand/hole_replay-$L corpora/wikidata.bz2           L 18 > $K/x1-L-$L.out
  $K/cand/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 18 --every 4 > $K/ho-L-$L.out
done
```

The `cand` arm sits in the candidate copy beside two shipped instances in the same binary, so the
three arms share one build, one layout and one process; the separate `ref` copy is only the
harness's own A/A. Run serially, nothing else running, like the whole call.

### 4.4 Expected run times (from smoke subsamples, scaled; not evidence)

Smoke, x1 every 8th program (30 blocks, 27.0 MB), default layout: tier R timed 42.8-44.7 ms a pass
(plan 24.6-26.6, finish 17.8-18.4), tier L chase 4.4-4.8 ms (finish of that run was partly warm, F5),
tier T 17.2-17.7 ms. Scaled to all 233 programs (x 7.77): R ~340 ms, chase ~36 ms, finish ~140 ms,
construction ~160 ms a pass, against the pricer's i9 x1 101.1 (construction), 42.6 (chase) and 127.8
(spell+check): construction runs ~1.6x i9 here and the chase ~0.85x (the VM's 2 MiB L2 and 504 MiB
L3 hide the chase's latency; F12). A cell = 3 arms x (1 + 18) passes plus capture and
per-pass hashing: x1 R ~25 s, L ~15 s, T ~10 s; held-out (1,001 programs, ~4.3x x1 bytes, harder
blocks) R ~1.5-1.7 s a pass, ~95 s a cell, `--every 4` ~25 s; dev R ~35 s.

### 4.5 Decision statistics

- Per round: cand/shipped and aa/shipped ratios of the pass's timed ms (and of plan and finish parts).
  Statistic: geometric mean of the per-round ratios with a two-sided 95% Student-t interval (t table
  of ab.rs:4230; same as screen.py and `paired_ratio_ci`), medians of each arm's ms, all printed by
  the replay (`#` lines).
- Validity: aa interval must contain 1.000 and its point lie in [0.985, 1.015]; zero `bad`; one hash.
- Kernel-to-whole-call bar. A tier ratio r saves (1 - r) x tier ms. To clear the materiality bar
  (10.58 ms x1, README.md:14) the **VM upper bound** must be at most: R 0.961, L 0.938, T 0.917
  (1 - 10.58/share). With the compute-lever transfer prior (~0.45x, F9) the bar needs a VM saving of
  ~23.5 ms x1: R 0.913, L 0.862, T 0.816. MLP/latency-hiding bodies (transfer 1.37x default): R 0.972,
  L 0.955, T 0.940. And a loop gain is an upper bound on its in-context gain (F9): a kernel screen only
  decides whether a body is worth a whole-call screen, never a verdict.
- Both layouts and both block populations (x1 dev and held-out, m/n 0.127 vs 0.17-0.26) must agree in
  sign; a layout-dependent result is an alignment effect until shown otherwise (F7).

### 4.6 Validation done here (smoke, not evidence)

- `kernel_patch.py` stages through the frozen `stage.py` (STAGE.json patch SHA `d08f02b2...`); the same
  edits as a git diff staged through `stage_tree.sh` built both layouts (1 m 14 s - 1 m 16 s, hole_replay
  default `3dc884a5...`, jcc32 `9f3fead9...`); `candidate_wrapper.rs` compiles in place of the template.
- Exactness: all passes `bad` 0 and one hash per run on x1 (R, L, T; L also with `--depth 1` in jcc32),
  dev R, d1200 R, x4 T, held-out T.
- Fresh-output check: after the `mmap` fix every pass took 6,592 faults for 26,999,025 B (4 KiB pages);
  three identical arms agreed within 1.1-3.3% a round over two rounds (R: 44.65/44.17/44.33 ms, then
  43.61/42.90/42.83; T: 17.54/17.16/17.33, then 17.72/17.15/17.31).

### 4.7 Known limits of the kernel harness

1. Single thread: no L3 or memory-bandwidth contention from three other workers, no fault contention
   on the shared output (`direct-route-wall-ledger`: kernel provisioning of the fresh destination was
   306 of 1,711 CPU ms at 4 workers, 204.8k faults). First-touch costs per page are therefore lower
   than in the 4-worker call; tier T and L inherit that bias.
2. Inputs warm: `construct` runs immediately before `chase` (as production does) but the records come
   from memory the previous pass touched (the VM's 504 MiB L3 holds them all); scan and MTF are not in
   any tier, so their costs (41.6 + 32.5 ms x1) cannot be screened here.
3. The glue in `Shipped::construct` duplicates `try_program` (open.rs:3580-3617); the per-block stored
   CRC check makes a divergence visible, but a master change to `try_program` must be mirrored.
4. The capture hook sits in the production path of the kernel copy (one relaxed atomic load per
   program block): never time a whole call on such a copy (3.2.6).
5. Non-program blocks (literal copies, RLE plans, the Segmented fallback; 249 + 24 of distinct-1200's
   1,200 blocks) and the stream and block CRC combination are outside every tier.

## 5. Not covered

- No timing benchmark of any arm (task rule); all times above are records or smoke, so the expected
  run times are estimates; the real per-round sd of the frozen harness on this VM is unmeasured.
- i9 transfer of either harness was not measured; ab.rs's full option set (`--settle`, `--spread`,
  `--pin`, `--prespin-ms`, `--hold-cpu`) was not reviewed in depth; whether the frozen `T95.get(n,
  2.0)` fallback matters (rounds outside its table) was not checked beyond n = 12.
- Of the ~400 composition probes only those named in section 2 were read; others (sentinel-tour-paid,
  direct-spell-fused-clmul-settlement, packed-quantum-uninit-spell, x4-core-ms-ledger,
  whole-output-provisioning r2/r3 beyond their corpus recipe) were skimmed for headers only.
- Lean semantics, proof obligations and the exactness suite are another worker's map (oracles.md);
  `hole_replay` checks block CRCs and output hashes only.
- callgrind/valgrind (available; no `perf`, `perf_event_paranoid` 2) was not wired into `hole_replay`;
  instruction and misprediction counts for a body would need `valgrind --tool=callgrind
  --branch-sim=yes` on a 1-round, `--every 8` run (synth-operation-holes/results/body-timing-vm.txt
  used 14 blocks that way).
- The kernel harness has no tier for scan/Huffman or MTF/RLE2 (captures of `Block` before
  `front_compact` would be needed) and none for the 4-worker epoch/finish scheduling.

## Files

- `map/harness-kit/kernel_patch.py` (SHA-256 `d08f02b2...`, as recorded in the staged STAGE.json),
  `kernel/hole_replay.rs` (`10e0362d...`), `kernel/candidate.rs` (`aff51c3d...`), `kernel/example.rs`
  (`a1fe012f...`), `kernel/candidate_wrapper.rs` (`06af88a9...`).
- `map/harness-kit/fresh_call.rs` (`5c8f40db...`), `paired_calls.py` (`49245efd...`),
  `stage_tree.sh` (`2408c6e1...`).
- Scratch only (not durable): staged copies and binaries under
  `/tmp/claude-0/s/467982003294/scratchpad/` (`stage-base`, `stage-kernel`, `stage-pic`), and
  `wikidata-distinct-1200.bz2` there (rebuild with `cut`, section 1).
