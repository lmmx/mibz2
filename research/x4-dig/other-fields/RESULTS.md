# x4-dig, lens 6: other fields — results

Run 20261217T204856Z-ac351a, branch `research/x4-dig-other-fields`. Research only: no `src/` change on
master, no i9 or workstation runs, no PR.

## Set-up (pins)

- Baseline: tag v0.5.33 = `3271d52f660922c0d5d08856b407fa67e069f665`, staged with `git archive` by
  [`stage.sh`](stage.sh), which appends a research hook to `src/lib.rs`
  (`research_attempt` = `placed::contiguous::budget::attempt_budget(data, w, MAX_OUTPUT)`, the
  direct whole-output route that `decode_parallel` takes on the i9; its admission
  `pool_workers_here` declines on this VM) and thread-CPU probe slots.
- Corpus: `corpora/wikidata.bz2` (SHA-256 `82f65ace…29915`, checked by `bench/corpus.sh`) repeated 4
  times, 838,800,784 B decoded. Every timed process first checks one attempt against
  `mibz2::decode` byte for byte ([`driver.rs`](driver.rs)).
- Timing: [`run.sh`](run.sh) interleaves arms process by process; each process times 3 calls and
  [`score.py`](score.py) drops call 0 and averages calls 1-2; medians over processes; paired ratios
  per iteration against the named control. In-API core-ms = `getrusage(RUSAGE_SELF)` user+sys
  delta around the call; API = wall of the call.
- Builds: every arm twice, default `cargo build --release` (fat LTO, cgu 1) and JCC-32B
  (`-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp`),
  rustc 1.99.1.
- Host: 4 vCPU KVM guest, Intel Xeon @ 2.30 GHz reporting AVX-512 FP16/AMX (Sapphire Rapids
  class), 2 MiB L2 per core, no SMT, THP `madvise`. **Not** the Haswell-class host of #3630: here
  default vs JCC-32B is flat (1.003-1.015 core-ms, inside noise), so this host does not carry the
  JCC erratum penalty.
- Noise: process-to-process spread of in-API core-ms is about ±10% at W=4 (1,530-1,980), mostly
  sys time (page provisioning on the guest). A 10% effect is visible at n=7; effects of 2-3% are
  not resolved. W=1 base: 1,532 core-ms (1,536 ms API); W=4 base: 1,696-1,713 core-ms (432-435 ms).

## Round 1: the cross-cutting compiler and memory-system levers (ideas 1-3)

Rationale: these need no oracle, because the arm *is* the free answer for the cost it removes
(code layout, branch weights, translation). If layout or TLB reach were worth 10%, the in-sample
profile arm would show it.

### Idea 1, PGO (LLVM IR instrumentation, `-Cprofile-generate` / `-Cprofile-use`)

[`pgo.sh`](pgo.sh). Two profiles: out-of-sample (`oos`, trained on a 63 MB text/source corpus
compressed with `bzip2 -9`, 4.4x, not Wikidata) and in-sample (`ins`, trained on Wikidata x1, an
optimistic ceiling). Both byte-exact.

| W=4, n=7 | core-ms | API ms | core/def (paired median [q25,q75]) | API/def |
|---|---:|---:|---:|---:|
| def | 1712.8 | 435.4 | 1 | 1 |
| jcc | 1715.2 | 435.5 | 1.0032 [0.988, 1.089] | 1.0122 |
| pgo oos def | 1787.5 | 455.5 | 1.0321 [0.984, 1.112] | 1.0398 |
| pgo oos jcc | 1716.0 | 439.8 | 0.9893 (0.9334 vs jcc) | 0.9770 |
| pgo ins def | 1716.2 | 435.4 | 1.0056 [0.938, 1.115] | 0.9936 |
| pgo ins jcc | 1752.2 | 449.1 | 1.0288 (0.9814 vs jcc) | 1.0314 |

Second batch (W=4 n=7 with BOLT): pgo ins def 1.0042 core / 1.0059 API vs def. W=1 n=5: pgo ins def
1462.8 vs 1532.2 core-ms, paired 0.9905 [0.936, 1.009] (0.9644 vs jcc).

**Ceiling: about 0-3.5%, in-sample; below the 10% bar. KILLED.** No arm of four moves both
builds the same way; the largest paired effect (oos jcc 0.933 vs jcc) is contradicted by oos def
(1.032). The decoder's hot loops are already shaped by hand (branchless, explicit SIMD, hoisted
branches); profile weights find no layout or inlining decision worth 10%.

### Idea 2, BOLT (post-link, instrumentation mode, `llvm-bolt-18`)

[`bolt.sh`](bolt.sh): link with `--emit-relocs`, instrument, train in-sample (Wikidata x1, W=4),
then `-reorder-blocks=ext-tsp -reorder-functions=cdsort -split-functions -split-all-cold`.

| | W=4 n=7 core-ms | paired vs own build | API ratio | W=1 n=5 core-ms | paired vs own build |
|---|---:|---:|---:|---:|---:|
| def | 1696.3 | 1 | 1 | 1532.2 | 1 |
| bolt def | 1705.8 | 1.0233 [0.924, 1.036] | 1.0094 | 1534.3 | 0.9653 [0.899, 1.114] |
| jcc | 1710.3 | 1 | 1 | 1516.8 | 1 |
| bolt jcc | 1690.2 | 1.0116 [0.988, 1.055] | 1.0111 | 1476.5 | 0.9734 [0.937, 1.027] |

**Ceiling: 0-3.5% even in-sample; KILLED.** i-cache, iTLB and taken-branch layout costs are not a
term of this size on this host.

What could still be wrong (1, 2): the i9 (Comet Lake) carries the JCC erratum that this host does
not, so layout levers could be worth more there, but JCC-32B alignment is already the known,
cheaper proxy for that (and #3630 shows it); a profile cannot add a cost that the build already
removes. PGO also cannot ship to crates.io users (they compile the source), only to wheels.

### Idea 3, huge pages for all heap (glibc `glibc.malloc.hugetlb=1`, THP madvise)

Same binaries, environment toggle (W=4, n=7, [results/r1-thp-w4.score.txt](results/r1-thp-w4.score.txt)).
Minor faults fall 209k -> 4.4-5.8k.

| | core-ms | user | sys | core/own ctl | API/own ctl |
|---|---:|---:|---:|---:|---:|
| def | 1672.4 | 1293.5 | 369.3 | 1 | 1 |
| THP def | 1614.1 | 1310.0 | 302.6 | 0.9651 [0.929, 0.982] 6/7 | 0.9642 |
| jcc | 1651.7 | 1276.0 | 361.8 | 1 | 1 |
| THP jcc | 1623.0 | 1310.1 | 309.2 | 0.9858 [0.952, 1.051] 5/7 | 0.9838 |

**Ceiling about 1.5-3.5%, all of it sys (destination provisioning); user is unchanged or up.**
So translation of the worker scratch (edges, OutQ, links, tape, dictionary) costs nothing
measurable: the construction is not TLB-bound even on a guest with 2-D page walks. KILLED for the
10% bar. The destination half is #3478's registered i9 question and is not pursued here.

### Stage timers at v0.5.33 (for the oracles)

[`patch_timers.py`](patch_timers.py): thread CPU around the Huffman read (t0), MTF/RLE2 front (t1),
Open construction (t2), program capture (t3, `edited_length` + the page chase writing the code
tape) and program finish (t4, spelling + tile CRC + the page faults it takes). Medians, n=8 calls
([results/r1-timers.txt](results/r1-timers.txt)):

| | core | user | sys | huff t0 | front t1 | construct t2 | capture t3 | finish t4 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| W=1 def | 1501 | 1209 | 285 | 173 | 136 | 462 | 132 | 546 |
| W=1 jcc | 1501 | 1220 | 293 | 177 | 141 | 468 | 132 | 545 |
| W=4 def | 1565 | 1230 | 336 | 170 | 131 | 461 | 143 | 584 |
| W=4 jcc | 1564 | 1211 | 349 | 171 | 130 | 459 | 145 | 599 |

The W=1 -> W=4 inflation (+4%) sits in finish and capture (the writing side and its faults), not
in construction or reading.

## Round 2: writer oracles (ideas 4, 5, 6 and the writer half of 8)

Round 1's surprise: nothing that changes *how* code runs (layout, profile, translation) moves the
decoder. The remaining levers in my lens change *what* is written: look-back direct spelling (4),
wild copy (5), CRC through the grammar (6), zstd-style literal/sequence split of the tape. Their
common ceiling is "the writer is free". [`patch_oracle_writer.py`](patch_oracle_writer.py) supplies
it: the driver publishes the exact output (from `mibz2::decode`, before the timed calls) and

- `copy`: `Program::finish` copies the block's bytes from that answer into its slice and keeps the
  32 KiB tile CRC (spelling free, but paid as a DRAM-to-destination copy);
- `tour`: as `copy`, and `Program::capture` also skips the page chase that writes the code tape
  (the deferred tour free; `edited_length` still runs, t3 falls 122-143 -> 16-17 ms).

Byte-exactness: the decoder still checks every block CRC against the stream, and the oracle
answer is checked against `mibz2::decode` first.

| W=4 n=7 | core-ms | user | sys | core/ctl | API/ctl |
|---|---:|---:|---:|---:|---:|
| ctl def | 1546.8 | 1190.7 | 342.4 | 1 | 1 |
| copy def | 1565.6 | 1118.5 | 441.9 | 0.9840 [0.970, 1.025] 5/7 | 0.9863 |
| tour def | 1395.6 | 944.0 | 439.0 | 0.9022 [0.859, 0.944] 7/7 | 0.8963 |
| ctl jcc | 1536.0 | 1185.5 | 321.2 | 1 | 1 |
| copy jcc | 1567.2 | 1102.6 | 464.6 | 0.9855 (vs ctl jcc) | 0.979 |
| tour jcc | 1460.8 | 974.8 | 458.1 | 0.951 (vs ctl jcc) | 0.956 |

| W=1 n=4 | core-ms | user | sys | core/ctl | API/ctl |
|---|---:|---:|---:|---:|---:|
| ctl def | 1413.6 | 1146.6 | 261.9 | 1 | 1 |
| copy def | 1510.2 | 1074.1 | 415.9 | 1.0582 | 1.0530 |
| tour def | 1312.8 | 945.7 | 378.2 | 0.9386 4/4 | 0.9384 |

Reading. Both oracles raise sys by 100-150 ms even at W=1 (no concurrency), with the same fault
count; the only common change is 839 MB more resident memory (the held answer) and its DRAM reads.
Arm `hold` (round 3) checks whether holding the answer alone does it. The user deltas are clean:

- **spelling free (copy): user -72 to -84 ms = 4.7-5.2% of total core-ms**, and that is against a
  DRAM copy, not zero cost; the true writer floor is a store stream of 839 MB, so spelling's full
  removable cost is about 5-8%.
- **tour free: user -210 to -245 ms = 14-16%**, of which the page chase (capture t3, 106-126 ms,
  ~7.5%) is the inverse-BWT walk itself, which no writer mechanism can delete.

**Verdict for ideas 4, 5, 6 (and the literal/sequence split):** each removes a part of the
spelling or the tape (look-back: tape writes and reads; wild copy: LONG dispatch; CRC combine: the
tile CRC, 69 ms at W=1 in #3630), so each is bounded by ~5-8% of core-ms *together*, below the 10%
bar. KILLED by ceiling without prototypes. Only deleting the chase as well (the walk) reaches
10%, and that is the construction's job, not a writer's.

## Round 3: from the surprises

Two surprises from rounds 1-2 drive round 3. (a) Nothing that changes how the same code runs
moves the decoder, which suggests the hot kernels are already ISA-dispatched and hand-laid; if
so, the compiler field's last lever, raising the ISA baseline (or multiversioning every function,
GCC `target_clones` style), should also be flat. (b) Holding the oracle's answer resident made the
decoder 3.5% faster with no oracle at all (arm `hold`, unrotated order: ctl always ran first),
which would be a memory-placement effect on the guest if real.

### Idea 14 as an oracle: x86-64-v3 baseline (the i9-10900K's ISA level)

[`buildv3.sh`](buildv3.sh), timers tree, W=4 n=8, arm order rotated per iteration
([results/r3-v3-w4.score.txt](results/r3-v3-w4.score.txt)).

| | core-ms | API | core/def | core/jcc |
|---|---:|---:|---:|---:|
| def | 1537.4 | 391.4 | 1 | 1.0237 |
| v3 def | 1520.3 | 385.3 | 0.9819 [0.949, 1.042] 5/8 | 1.0051 |
| jcc | 1504.7 | 380.8 | 0.9769 | 1 |
| v3 jcc | 1553.6 | 395.1 | 1.0037 | 1.0336 [1.027, 1.059] 1/8 |

**Ceiling 0-2%; KILLED.** Whole-program AVX2/BMI2/LZCNT codegen adds nothing to the runtime
`Kernels::detect` dispatch already in place: function multiversioning has no room on x4.
(Stage timers move by under 10 ms each.)

### The `hold` effect is an order artefact

Re-run with the arm order rotated each iteration (W=4, n=8,
[results/r3-hold-rot.score.txt](results/r3-hold-rot.score.txt)): hold/ctl = **0.9996**
[0.960, 1.014] 4/8, API 0.9919. The earlier 0.9646 came from position (the second process of each
iteration). Consequence for rounds 1-2, which ran unrotated with the control first: their ratios
can carry a position bias of a few %, enough to matter only near the bar. The two results near a
verdict boundary (THP -3.5%, tour oracle -10%) were re-run rotated (below); [`run.sh`](run.sh) now
rotates by default.
