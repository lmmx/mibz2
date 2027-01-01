# Pricing the shipped decoder at v0.5.42

**Use the measured route account for screening.** All 17 entries in the older
register lapse here. The eight independent checks on the released account all
predicted too little time. The largest unresolved question for prediction is
how much a different path mix costs at ten threads. For optimisation the largest
pool of time is spelling into fresh output. No new i9 result, decoder change,
queue entry or qualification is part of this checkpoint.

[Price crosswalk](#crosswalk-of-the-17-historical-prices) ·
[Operation counts](#what-the-release-actually-did) ·
[Forecast errors](#error-uncertainty-and-the-new-freeze) ·
[Targets](#cost-ranked-targets) ·
[Workstation handoff](#physical-measurement-and-handoff)

## What the planner actually computes

`python3 research/cost-map/plan.py audit` joins the register, source changes,
route crosswalk and original residuals. `prices` prints the actual table and
`screen` the ranked CPU costs and conditional retirement scenarios. The
[CLI examples](../README.md) include a new file. For stage s, API a and file f,

```text
user_ns[s]   = measured_user_ns_per_unit[a,s] * input_count[f,unit[a,s]]
kernel_ns[s] = measured_kernel_ns_per_byte[a,s] * output_bytes[f]
wall_ms      = sum(user_ns + kernel_ns) / (1e6 * measured_cpu_over_wall[a])
```

The user can change counts or user prices for sensitivity analysis. A stage
enters once, even when several old names point to it. Unresolved time remains
charged. The denominator holds concurrency and path mix fixed. There is no
free throughput from deleting worker effort on a serial critical path. Adding
stall time, page costs, a tail multiplier or an overlap discount to this sum
would count part of the call twice.

The source is [139e39d32](https://github.com/lmmx/mibz2/tree/139e39d32f452fc86df4fcc0b93f2b9b2301da32),
locked release defaults, rustc 1.99.1 (58cf8f9c3). The physical
[31 December account](../calibrations/v0.5.42/calibration.json) records the
i9-10900K, driver binary 98ef7567…, reference agreement and evidence at
9c132be1. The [ledger](../calibrations/v0.5.42/ledger.json) gives simulated x1
work and conservative source dependencies, including possible inlines and
assembly. An include is insufficient evidence that a path ran. The current
price table requires matching Git objects for src, Cargo manifests and lock,
.cargo, build script and toolchain, clean inputs at HEAD and exact evidence
hashes. A historical ref in the exporter describes that ref only. A missing
commit is unknown. A new release needs a new review even at the same speed.

| API | training file | measured CPU / wall | scope |
|---|---|---:|---|
| one | x1 | 1.00 | decode, fresh output |
| whole | x4 | 9.64 | decode_parallel(10), fresh output |
| stream | x4 | 6.21 | BzReader::parallel(10), scanner, seven workers and consumer |
| memory | x4 | 9.47 | BzReader::parallel_in_memory(10), nine workers and consumer |

The reader driver borrows buffers with fill_buf and consume. It checks a
separate decode before draining timed calls. A copying Read client is outside
this scope. The whole-output driver hashes and frees after the call. x4 repeats
the same October Wikidata windows four times. It supplies no independent files.

## Crosswalk of the 17 historical prices

Counts below are x1, with x4 four times larger unless a construction count
is given explicitly. Input counts from [counts.rs](../recalibration/counts.rs)
include 11,854,933 compressed bytes, 24,978,868 symbols excluding EOB,
16,327,418 column records cut at 127, 26,576,374 rows in maximal runs of
length at most 16 (m), 755,019 longer runs (strips), 12,029 RLE quads and
209,700,196 output bytes. They are proxies across all 431 blocks. The
machine-readable crosswalk provides the exact pin, unit, count and source
set per affected cell, including old measured_at and valid_at. All old
coefficients are excluded.

| Old registration | Real work and scope | Disposition |
|---|---|---|
| huffman_scan | huff, block and stream scan by symbols. Whole also has joined lanes and fused Huffman/rank by symbols | Split by executed code |
| mtf_rle2 | mtf, runs and runs/ranks by records. Joined fused loop already charged | Split |
| rle1, fallback_bwt, crc on unfused routes | Interval edits, final RLE, BWT fallback and CRC by output. Inline work may be in spelling | Split. Large fallback lacks a calibrated row price |
| pass1, elim_construct, elimination, elim_seal | Front and residual pass by records, open/endpoint induction by strips | Keep aggregate induction. No independent step or seal charge |
| chase_or_walk, spelling, spell_settle | open/out_tail_tour traversal and copying by m, residual settle and CRC by output | Split by sampled instruction |
| magic_scan | magic_avx2 and candidate search by compressed byte, whole and memory | Use route aggregate |
| other_overhead | Allocation, scheduling, libc with unknown caller, reader driver and unmapped samples by output | Keep distinct |
| par_fused table | Internal pool lacks a separate measured API cell | Retire |
| wiring | open and outq edge construction by m | Replace the provisional fraction with measured aggregate |
| wiring band_ns | Actual bands depend on route, within wiring | Retire VM increment. Need independent variation at fixed m |
| long_visit 1T | Sealed long dictionary tags, one | No separate ns per visit |
| long_visit 10T | Sealed tags, or after dictionary edits on whole | No extrapolation from 1T |
| first_touch per page | Kernel time per output byte, especially fresh one and whole | No separate fault count or charge |
| first_touch matched | Historical controls, interaction and residual | Retire. Need contemporaneous fresh versus reused comparison |
| stream workers (6) | Seven observed on stream, scanner busy 97.2% | Retire fixed worker factor |
| output release inside timer | Zero such releases on one and whole | Retire subtraction |
| tail factors | Whole CPU/wall already includes idle and tail effects. No internal pool cell | Retire. A marginal tail price needs per-worker end times |

The 0.5.24 ideal-parts receipt (ebaec663) and 0.5.33 floors stay historical.
They do not bound the shipped kernels. The 0.5.35 VM band estimate and fresh
page residual do not become current because a file name survived.

## What the release actually did

[operation_counts.py](../operation_counts.py) instruments a disposable archive
at the rank and record construction exits, Program::edit, direct output, Cells
admission and T-vector walk entries. It uses the ledger's ten-core dispatch
override for parallel calls on this VM, one decode with output length/hash
guards and the clock disabled. [census.json](census.json) is a count receipt.
It contains neither a release binary measurement nor a timing. The Open, Cells
and Segmented block and row totals partition every measured cell. No Cells
admission or XOR construction occurred in this census. Scheduling can change
the direct-output count.

A [second build and count](repeat.json) reproduced every construction,
fallback and edit total. Direct-to-destination blocks changed from 145 to
169 of 932 on x4, 44 to 56 of 350 on c02 and 76 to 60 of 387 on c05.
The instrumentation can perturb scheduling. Treat placement as a per-run
observation. Do not put a deterministic direct fraction into the model.
The matched Callgrind sweep deltas repeated exactly despite a different
binary digest. The receipt lists every changed JSON field and both hashes.

| Input and route | Open blocks | Retained rows | Actual thick strips | Bands | Sealed LONG tags | After edit | T-vector rows at n ≥ 65,536 |
|---|---:|---:|---:|---:|---:|---:|---:|
| x1 one | 233 | 26,567,581 | 755,021 | 827,858 | 1,708,133 | — | 0 |
| x4 whole | 932 | 106,270,324 | 3,020,084 | 2,455,768 | 6,832,532 | 6,832,204 | 0 |
| x4 stream or memory | 932 | 106,270,324 | 3,020,084 | 3,311,432 | 6,832,532 | — | 0 |
| c02 whole | 350 | 73,113,853 | 1,121,540 | 1,658,104 | 3,502,825 | 3,502,828 | 9,899,663 |
| c05 whole | 387 | 74,711,684 | 1,470,927 | 1,925,434 | 4,118,596 | 4,118,586 | 0 |

Three consequences follow.

1. At identical retained work, whole builds **25.8% fewer bands** than
   stream or memory. A shared per-row price misses this. Neither the historical
   band coefficient nor a ratio of two whole stage costs isolates its effect.
2. On whole the edited dictionary differs by −328 LONG tags on x4, +3 on c02
   and −10 on c05. Count tags from each retained edge at the appropriate
   boundary. A tag is a potential copy, not an assembly hit or a cycle price.
3. x4 has 35,580 tiny fallback rows. c02 has 9,906,205 fallback rows, including
   **eleven full-size blocks**. c05 has 1,745 tiny rows. The fallback stage
   costs 0.150 [0.068, 0.231] CPU ms on whole x4. Scaling by output predicts
   only 0.058 CPU ms on c02. This is the highest priority *missing workload*
   price for the worst miss. It does not explain the residual on its own.
   A slow block near a parallel join can also reduce effective concurrency.

The planner checks the Open density, retained-row and strip caps at
`MIN_SEGMENTED` and above on new TSV files. On c02 it found exactly the same
9,899,663 rows (zero-based blocks 54, 69, 361, 409, 433, 437, 447, 472, 477,
480 and 484). It found none on x1, c05, c01 or c06. This proxy cannot see all
header, run-route and retry decisions. It flags extrapolation without
changing a frozen number. A missing split is never a measured zero.

## Error, uncertainty and the new freeze

[Original i9 validation](../calibrations/v0.5.42/validation.json), reproduced
without fitting. Residual is predicted minus observed. Brackets transform the
published 95% wall intervals at fixed prediction. They omit price estimation,
file variation and day-to-day variation.

| API | File | Predicted ms | Measured ms | Residual ms [95%] | Error |
|---|---|---:|---:|---:|---:|
| one | c02 | 529.34 | 538.07 | −8.72 [−19.30, −6.53] | −1.62% |
| one | c05 | 543.94 | 548.63 | −4.70 [−12.99, −2.85] | −0.86% |
| whole | c02 | 60.02 | 75.59 | −15.57 [−15.72, −14.85] | −20.59% |
| whole | c05 | 61.69 | 64.74 | −3.05 [−3.30, −2.78] | −4.71% |
| stream | c02 | 86.00 | 97.01 | −11.01 [−11.25, −10.81] | −11.35% |
| stream | c05 | 87.73 | 94.95 | −7.22 [−7.49, −6.75] | −7.60% |
| memory | c02 | 64.51 | 79.62 | −15.10 [−15.80, −14.53] | −18.97% |
| memory | c05 | 65.78 | 70.30 | −4.52 [−4.59, −3.82] | −6.44% |

Eight of eight fast. Equal-weight signed bias −9.02%, mean absolute error
9.02%, worst 20.59%. Output-only mean absolute error 39.70%. Two files across
four APIs are two file draws. The contrast between one and whole suggests
examining worker imbalance and first touch alongside the fallback path.
For example, at unchanged 9.64-way occupancy the c02 whole error is
equivalent to 150.02 [143.10, 151.46] missing CPU ms. At unchanged CPU
demand the observed wall would imply 7.65 [7.64, 7.73] effective processors.
Both ranges vary only the observed wall across its original interval. The same two scenarios for c05
give 29.38 CPU ms or 9.18 processors. Those are alternatives for sizing the
measurement, not additive costs or measured occupancy on the December files.

[Forecasts](frozen.json) were committed in 84fd85777 before new timing.
The original account and the output-byte null are unchanged. A challenger
multiplies wall by each route's median observed/predicted on the two old
files. They are development data for that challenger alone. The range uses
the two individual ratios. It is a sensitivity range without a probability
claim. No c01 or c06 timing has been used or scored.

| API | c01 original → challenger [range], ms | c06 original → challenger [range], ms |
|---|---:|---:|
| one | 533.44 → 540.14 [538.05, 542.23] | 529.37 → 536.01 [533.93, 538.09] |
| whole | 60.34 → 69.66 [63.32, 75.99] | 59.92 → 69.17 [62.88, 75.46] |
| stream | 85.95 → 94.98 [93.02, 96.95] | 85.76 → 94.77 [92.81, 96.74] |
| memory | 64.51 → 74.28 [68.95, 79.61] | 64.31 → 74.05 [68.74, 79.37] |

The two December 14 whole-block cuts come from distinct 32 MiB ranges
(463 and 400 blocks), disjoint from c02/c05 and the October training
windows. Same corpus family, no transfer claim to text or other files.
[The rule](RULE.md) compares bias, mean and worst absolute error jointly.
The paired reader and whole residuals may be correlated. A bias correction
that absorbs c02's special fallback mix could overshoot both new chunks.

## Off-i9 checks and what they suggest

The Xeon VM ran the archived default decoder with CRC and decoded hash
checks. The four APIs rejected a flipped bit at offset 10 in x1 (block CRC)
and x1 truncated to 30 bytes. The counting tool also failed both inputs.
Use `plan.py predict --mode whole --bz2 FILE` to check counter exit status,
compressed hash stability and independently decoded length before pricing.
An external TSV cannot attest that its producing command succeeded. The matched inversion driver compares bytes with independent
Segmented inversion before the repeated sweeps. The optional
[Callgrind check](simulation.json) subtracts a one-sweep run from two sweeps,
so setup and parity decodes cancel. One additional sweep of the 24 blocks
adds 21,767,682 simulated traversal instructions for Open with zero lazy
delta, or 184,237,105 lazy-induction instructions with zero traversal delta.
These are different phases, not competing end-to-end times.

[Whole-route simulation](route-simulation.json) uses the published ledger's
ten-core dispatch override and classifier in separate processes, once per
input. D1 and I1 are 32 KiB 8-way, simulated last cache 256 KiB 4-way,
64-byte lines. Thus “L2 misses” are misses of the simulated second level.
There is no simulated L3 service time, parallel schedule estimate or
conversion into physical cycles. Driver hashing is outside the real timing
windows and excluded from the comparison.

| Whole, one decode | x1 | c02 | c05 |
|---|---:|---:|---:|
| Simulated non-driver instructions, millions | 1,784 | 4,625 | 4,594 |
| Fallback BWT instructions | 226,878 | 102,743,134 | 88,088 |
| Residual MTF + pass 1 instructions, millions | 18.70 | 204.74 | 11.64 |
| Fallback simulated L2 misses | 173 | 9,298,318 | 98 |
| Traversal simulated L2 misses, millions | 10.39 | 44.86 | 44.47 |
| Traversal simulated L2 misses / actual retained row | 0.391 | 0.614 | 0.595 |

The similar total instruction counts hide very different paths. Extra work
on c02 coincides with fewer induction instructions. Both new-to-training
files put more simulated pressure on traversal per retained row. Compare
these differences in the physical passes, including MTF and pass 1 when
checking fallback. If they disappear or the slow call has no corresponding
increase in cycles, investigate the join and fresh-output work instead.
The simulated miss counts do not explain the size of the wall gap.

## Cost-ranked targets

Priority by **user CPU ms on whole x4**. Total includes kernel time and its
reported sampling interval. The last numeric column is the sensitivity in
wall ms to 10% less user work with everything else held fixed. It is useful
for sizing a test, not a forecast of a particular edit.

| Rank and stage | User | Kernel | Total CPU ms [95%] | 10% | Next discriminating test |
|---|---:|---:|---:|---:|---|
| 1 Spelling | 167.57 | 169.73 | 337.30 [335.80, 339.99] | 1.74 | Stratify direct versus taped emission at matched edited widths. Test coalescing adjacent short outputs within a page. Reject if extra descriptor traffic offsets fewer stores or CRC work rises. |
| 2 Traversal | 138.73 | 40.93 | 179.66 [177.00, 182.29] | 1.44 | Compare the next page's edge working set at equal retained rows. Try restricting simultaneous cold page starts only where pressure and exposed stalls rise together. Reject if lost parallelism costs more. |
| 3 Joined front | 136.90 | 0.01 | 136.91 [135.61, 138.29] | 1.42 | Count repeated symbol or rank work on dense refusal. Preserve enough front state to avoid a second pass only on the expensive cases. Charge its construction and memory on easy blocks too. |
| 4 Induction | 118.11 | 0.56 | 118.67 [117.79, 119.78] | 1.23 | Compare equal strip counts with different endpoint and dictionary work. Batch only the high-expansion strata if instructions per strip and combined build time fall. |
| 5 Wiring | 97.29 | 0.04 | 97.33 [96.50, 98.29] | 1.01 | Vary actual band fragmentation at fixed m. Compare cursor reloads and line fills. Test grouped adjacent writes only if total seal plus wire plus traversal improves. |

**Largest missing marginal prices.** First, the path change above has no
large-walk example in training. Second, whole has 225.95 CPU ms of kernel
time, 210.66 in spelling and traversal together. Do not call all of it a
page-fault saving. A separate matched fresh/reused control with per-stage
minor faults, user/kernel cycles and identical output semantics is required
before claiming a first-touch increment. Third, cache exposure and worker
finish times can change independently of m. Include RSS, scratch, guarded
inputs and full byte/error parity in any candidate test. Treat layout changes
as new builds with matched default and JCC32 controls. No JCC32 price exists
in this account.

On one x1, rank construction leads user time (36.44 ms), while RLE1
contains 34.91 kernel ms. On stream, rank construction consumes 173.24 CPU
ms but the scanner is 97.2% busy. On memory, the consumer is 99.3% busy.
Avoid assigning worker savings to wall before measuring station balance.
Leave streaming qualification and any other queued work independent.

### A conditional floor at the actual stage mix

The 10 GB/s x4 budget is 83.88 ms against 103.97 ms for whole. At observed
parallelism the gap costs about 194 CPU ms. Even the full user cost of any
one stage is smaller. Together the top five represent 658.60 user CPU ms.
A 10% cut across all five at fixed mix would save 6.83 wall ms, leaving
about 13.26 ms to find. `screen` uses each stage's measured CPU time times its
retiring-slot fraction, i.e. the service time at full retirement occupancy
with the same number of retired slots and clock. Kernel work is already
included in the top-down samples. Leave unresolved, libc, driver, overhead
and unavailable stages unchanged, divide by the observed CPU/wall ratio,
and respect at least the scanner's Huffman service on stream.

| Route | Observed ms | Full retirement scenario ms |
|---|---:|---:|
| one x1 | 228.33 | 115.78 |
| whole x4 | 103.97 | 40.25 |
| stream x4 | 137.89 | 74.70 |
| memory x4 | 104.15 | 51.14 |

This optimistic fixed-work scenario ignores issue limits, unavoidable misses,
dependencies and changes to critical paths. Algorithms can change work and
frequency. It is neither an achievable bound nor a prediction interval.

## Physical measurement and handoff

**Pending independent review. No run has been requested.** Keep the
workstation free for #4233 and all existing jobs. No queue row, ready tag,
merge, rerun or independent change of workstation settings is implied.
Use the branch tip for the planner and exporter. The hardware recipe has
its own earlier, immutable pin below. Later CLI and documentation changes
do not enter the measurement or scoring code.
Review the recipe pin, especially the Intel event map, classifier,
input hashes and loss rules. Do not switch the active workstation checkout.

### Review and reproduce off the i9

In a separate clean clone with the usual repository benchmark dependencies
(Linux x86-64 AVX2, Git, just, rustup with 1.99.1, Python 3.11+, lbzip2,
libbz2 and binutils), use the exact recipe commit. A normal clone includes
the historical commits needed by `plan.py audit`. The recipe fetches the tag
and pinned bench-data object if absent.

```sh
git fetch --no-tags origin refs/heads/research/planner-0542-calibration
git worktree add --detach ../mibz2-demand-0542 766c34591ba710efcf0b0843d853ba3711b5320b
cd ../mibz2-demand-0542
just validate-bench-planner-demand-i9
```

For optional reproduction set `MIBZ2_DEMAND_WORK` to the **absolute**
work directory printed by that dry run, in this checkout. The last two
commands also need Valgrind with Callgrind. The census builds another
archive and checks the decoded bytes. Only counts are comparable across
these differently instrumented builds. Direct placement and scheduling
may vary, and temporary paths can change binary hashes.

```sh
python3 -B research/cost-map/plan.py audit
python3 -B research/cost-map/operation_counts.py
python3 -B research/cost-map/demand/simulate.py
python3 -B research/cost-map/simulate_routes.py
```

### One physical attempt, once reviewed, green and clear of #4233

Use the normal [workstation procedure](../../../frontier/OPERATIONS.md#workstation-recipes-one-tarball-back)
at the same approved pin. For a maintainer submission from that dedicated
worktree the command is

```sh
just submit bench-planner-demand-i9
```

If the workstation uses Podman housing, use the normal reviewed queue or
`submit-when-ready` path at that pin. Do not override the housing choice.
Never run the bare benchmark followed by submit. That would run it twice.
This diagnostic belongs on the physical i9-10900K with all 20 logical CPUs
available, SMT on, no other workload, and working perf with DWARF and raw
event access. The runner checks the CPU, topology and preflight groups
without changing permissions or affinity of the calling shell. It uses
`taskset` only for the isolated comparator processes, allowing one logical
CPU per physical core in their mask. Public APIs run with original affinity.
Release inputs come from the tag via Git archive. The compiler, input hashes,
script hashes and binaries are recorded. These binaries may differ from the
December driver byte for byte. No feature flag, decoder patch, timing price
or JCC32 extrapolation enters the probe build.

Allow for preparation separately, then a hard 1,800 s limit for the study.
The runner checks preflight event availability and ≥99% running time in
each group. It saves the frozen forecast and monotonic receipt before
timing, then collects six alternating rounds of unsampled walls, four calls
per one cell and six per parallel cell. Every output length and hash must
match. It then records six rounds × fourteen cells × four user-only passes
at 3,000 Hz with 512-byte DWARF stacks and CLOCK_MONOTONIC. Periods are
assigned to the exact call windows by executable mapping and symbolised
instruction address. The per-pass loss and unmapped-cycle limits are each
1%. No requirement to expose kernel symbols. This new study cannot replace
the original user/kernel split or certify an absolute physical price.

| Pass | Events in addition to cycles:u | Interpretation |
|---|---|---|
| lines | instructions, ref-cycles, r0151, r1ff1 | Retired instructions, frequency control, L1D replacements and L2 lines in. 64 B per line, aggregate GB/s equivalents |
| pressure | r2724, r3824 | L2_RQSTS.ALL_DEMAND_MISS and PF_MISS. Do not sum overlapping masks |
| requests | r4f2e, r412e | LONGEST_LAT_CACHE.REFERENCE and MISS. Reference rate per wall ns across workers, and per sampled active cycle |
| stall | r50005a3, r60006a3 | CYCLE_ACTIVITY.STALLS_L2_MISS and STALLS_L3_MISS with CMASK 5 and 6. Stalled execution with an outstanding demand-load miss |

Intel [perfmon SKL client](https://github.com/intel/perfmon/blob/main/SKL/events/skylake_core.json),
GenuineIntel-6-A5 mapping, V59, event file blob
ae95ceeb47ac00d4398cfbc8c6e09a017207c550. LLC references include speculative
and some prefetch requests and RFOs, omit some traffic and carry SKL057.
A line-equivalent rate is neither DRAM bandwidth nor the fabric's exact
request count. Sampling can skid, frequency change, and multiplexing during
collection is not ruled out by preflight. Check the raw per-pass cycle
denominators and compare the controls before attributing a change.

### Separate traversal and lazy response

The [older joint curve](../../explorations/model-calibration/README.md)
failed even at similar modelled loads (73–95 requests in flight for ten
walkers versus 88 for ten lazy workers). Do not transfer its fitted latency
or inferred overlap fraction. Here a response is a table indexed by
**kernel, phase and worker count**. At 1, 6, 8 and 10 workers each thread
inverts the same 24 outright-admitted blocks 16 times after warmup, starting
at different offsets. One sweep has 21,599,601 rows, 1,408,399 records,
2,310,769 thin rows and 1,283,825 lazy letters. Working sets are private
except for read-only inputs. This varies pressure at fixed per-worker work,
not fixed total bytes. LazyCells is an explicit comparator. It is not the
default OpenCells fallback.

Keep `chase_or_walk` per m separate from `lazy_induction` per lazy letter.
Compare both per block. For each phase and width report instructions, line
fills, references divided by the full concurrent window, and L2/L3 miss
stall cycles per active cycle. Exposed cycles per reference are a same-round
ratio of per-call periods from different passes. Never add overlapping stall
events, infer service latency, pool the phases or add these cycles to a
measured CPU price. Zero samples leave a metric missing. The phase rate is
its contribution to the whole window, not its peak instantaneous request rate.
A pattern worth following is a rising controlled wall ratio and stall cycles
per block at stable instruction demand, after inspecting core/reference
cycles. Frequency, shared input, scheduler noise and cache capacity also
change with width. A whole-inversion wall alone cannot localise causality.

### Check the receipt

Preserve failures and incomplete attempts. If upload alone fails, use
`just submit-bundle <tarball>` on the retained bundle. Verify the receipt's
SHA-256 and unpack that exact evidence commit in a scratch directory.
At the reviewed recipe pin run

```sh
python3 -B research/cost-map/demand/readback.py /absolute/path/to/unpacked/run-YYYYMMDDTHHMMSSZ
```

The verifier checks pin, build and input identities, the pre-timing receipt,
all windows and grid sizes, thread and address period totals, profiles,
paired perturbations and scores. The bundle contains reduced samples and
address maps, not perf.data. The verifier cannot establish physical origin
on its own. Inspect console, hardware, preflight, omissions and matching
binary hashes in the workstation receipt. `profiles.json` reports medians
and round spans, `perturbations.json` paired ratios and intervals,
`scores.json` the original, challenger and byte-null errors. Treat absent or
insufficient cells as unresolved. Apply [RULE.md](RULE.md) without re-fitting.
Report new evidence separately. No automatic publication or price promotion.
