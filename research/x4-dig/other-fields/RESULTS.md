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

(in progress)
