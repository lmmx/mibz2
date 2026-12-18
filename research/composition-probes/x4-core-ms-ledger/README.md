# x4-core-ms-ledger: what still sets the Wikidata ×4 wall after the deferred tour

Investigation `decoder-composition--x4-core-ms-ledger`, mechanism
`qbase-whole-output-core-ms-attribution`. Research only: no production, release, queue or
workstation change.

## Question and contract

After the deferred interval tour (qbase, #3481, read back in #3604), the complete
`decode_parallel` call on i9 Wikidata ×4 (838,800,784 B, ten unrestricted threads) takes
146.76 ms. 10 GB/s needs about 84 ms. Two questions:

1. Is that wall set by a critical path (a serial station, a straggler, waiting) or by the
   total work spread over the busy cores?
2. Where does that work go, and which of it is avoidable output rather than computation?

Control: the #3604 candidate role `34f82d25ac29caa6ae7a80836998d27161677b6f`, qbase staged
exactly as its i9 `stage.py` stages it (0.5.31 baseline `a264d6e9` plus the probe, built
with `--cfg arm_ew_full`). Contract: byte-exact output of the public decoder. Every timed
process first checks one attempt against `mibz2::decode_parallel` byte for byte.

Frozen falsifiers (in the claim before any data):
- The wall is not throughput-bound if the i9 x4 utilisation is below ~9 busy cores, or if the
  conversion slope dAPI/dCPU between arms departs from about 1/10.
- An elimination arm counts only if it lowers in-API core-ms (user + sys around the call) and
  the call time in the same paired run, with output exact.

## 1. The wall is total work over ~10 cores (i9, frozen #3604 samples)

`util.py` on the #3604 bundle (`origin/evidence` `ac48ce9c`, SHA-256 `4e0abc31…`, both
batches, 16 pairs per cell). Outside the call the child reads, hashes and tears down on one
thread, so `cpu − (wall − api)` estimates the CPU spent inside the call. Full output:
[results/i9-3604-utilisation.txt](results/i9-3604-utilisation.txt).

| x4 arm | API ms | in-API core-ms | busy cores |
|---|---:|---:|---:|
| stock (0.5.31) | 170.85 | 1750.2 | 10.26 |
| fused | 160.49 | 1647.6 | 10.27 |
| qbase | 146.76 | 1513.0 | 10.33 |
| qearly | 148.08 | 1527.5 | 10.32 |

Every pair of arms with a CPU difference converts it to call time at a slope of 1/9.7 to
1/9.9 (qbase→stock: +237.2 core-ms, +24.08 ms). Neither falsifier fires. The call keeps
about ten cores busy throughout. There is no serial station or tail left to shorten.
**The wall is in-API work divided by about 10.3.** At the same occupancy, 84 ms means about
**865 in-API core-ms, 43% less than qbase's 1513.**

The instrumented VM run below agrees. Its four workers are busy 3.92–3.95 of 4 cores, and
lock and condvar time in `take` is 0.1%.

## 2. Where the core-ms go (VM, qbase, Wikidata ×4, four workers)

`stage.py` adds thread-CPU timers (`CLOCK_THREAD_CPUTIME_ID`) around existing calls only.
`driver.rs` calls the #3481 placement attempt directly, because its i9-only admission
declines on this VM. `run.sh` interleaves processes under one host-wide lock; `score.py`
takes medians of rounds 1–2 of each process. A timer-free build (O) checks overhead: in both
runs its call time is no faster than the instrumented one (423.6 vs 410.5 ms, 466.2 vs
448.7 ms).

Run 1 ([raw](results/vm-4w-run1.txt), 12 rounds per arm), qbase L, 1612 in-API core-ms
(user 1312, sys 342, 205,562 minor faults). The construct split comes from a single-process
run with extra timers. Run 2 ([raw](results/vm-4w-run2.txt)) gives the same shares.

| stage | core-ms | share | what it is |
|---|---:|---:|---|
| candidates | 43 | 2.7% | parallel block-magic search |
| huff | 173 | 10.7% | Huffman read of every candidate |
| front_runs | 142 | 8.8% | MTF and RLE2 into runs |
| construct: first pass | ~150 | ~9% | OutQ fill (`construct_first_slot8`) |
| construct: finish | ~333 | ~21% | endpoint reduction, wiring and induction |
| capture | 147 | 9.1% | program capture (deferred tour) |
| finish_prog: spelling + tile CRC | ~338 | ~21% | from the prefault oracle P |
| finish_prog: page provisioning | ~268 | ~17% | first touch of the fresh destination |
| other, waits | <10 | <1% | |

Page provisioning comes from a paired oracle. Arm P writes every destination page once
before the timed epoch. Workers' `finish_prog` falls from 606 to 338 core-ms, and the serial
prefault itself costs 334 core-ms for 235,000 pages (1.42 µs a page on this guest).

Each output byte is written once: `Program::emit` spells the u16 code tape of the retained
rows straight into the block's destination interval and takes the tile CRC behind it. No
whole-output intermediate copy is left to drop. The intermediates are per block: runs, OutQ,
edges and links, and the code tape (2 B per retained row). Work is spread across the whole
pipeline. No single stage can be removed for the 43%: removing all of Open construction
(~30%) would still miss.

## 3. Elimination arm H: whole-destination huge pages (falsified on the VM)

Closest prior attempts: #3466 (a large-page hint on the pool's result, broken by growth
after interior advice through `mremap` EFAULT) and #3478 (process-wide
`GLIBC_TUNABLES=glibc.malloc.hugetlb=1`, i9 registration open, not duplicated here). What
changed: since 0.5.31 the destination is one fixed-capacity `alloc_zeroed` that never grows.
So the library itself can advise the whole 2 MiB-aligned interior once (`MADV_HUGEPAGE`)
without the EFAULT failure, and no user environment variable is needed.

Run 2 (12 rounds per arm, same binary, environment toggle):

| arm | API ms | user | sys | in-API core-ms | minor faults | AnonHuge MiB | RSS MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| L qbase | 448.7 | 1399.9 | 347.0 | 1757.7 | 205,420 | 0 | 911 |
| H + MADV_HUGEPAGE | 446.1 | 1442.8 | 322.1 | 1759.4 | 2,350 | 798 | 913 |
| P prefault oracle | 742.5 | 1489.5 | 354.1 | 1833.4 | 235,854 | 0 | 912 |
| O timer-free | 466.2 | 1461.8 | 360.4 | 1825.7 | 205,704 | 0 | 913 |

**Verdict H: NO GAIN on the VM.** Faults fall 99%, but in-API core-ms do not move (1759.4
vs 1757.7) and the call is 0.6% faster, within noise. The kernel cost moves into whichever
block first touches each 2 MiB page: `finish_lit`, which writes only 35 KB of tiny blocks,
rises from 3 to 122 core-ms. On this guest provisioning is mostly zero-filling fresh memory
the kernel must hand out, not trap overhead. Huge pages do remove the 37 ms `munmap` after
the call (39.1 → 2.5 ms), but that time falls outside the API.

Consequence. A fresh `Vec` from fresh mappings must be zero-filled by the kernel, and only
recycled memory avoids that (the lent route; a caller-owned destination). For the public
fresh-buffer contract, page provisioning is a floor to price, not a term to eliminate, unless
bare metal splits it differently. The VM cannot settle the i9 split between trap overhead and
zeroing. #3478's registered i9 run records `sys_s` and `minflt` and owns that question.

## What would move the wall next

Because the wall is work over about ten cores, any lever pays one for one at about 1/10.
The 648 core-ms to remove fall into three groups of comparable size:

- construction (first pass, endpoint/wiring/induction finish, capture): ~40%;
- reading (candidates, Huffman, MTF/RLE2 front): ~22%;
- writing (spelling + CRC, provisioning): ~38%, of which provisioning is not avoidable
  under the fresh-buffer contract.

A 43% cut therefore needs construction removed or avoided and a reading-side cut combined;
spelling alone and provisioning cannot supply it. The paired-gap / contraction lead (#3449)
attacks the 21% endpoint/wiring/induction finish. This ledger names it as the largest single
avoidable computation term, and charges its rescue there.

VM shares do not transfer one to one to the i9 (frontier/DECODER.md transfer ledger: ALU
stations ~0.45×, MLP stations above 1×). The shares here rank terms. They are not i9
milliseconds.

## Reproduce

```sh
git worktree add CAND 34f82d25ac29caa6ae7a80836998d27161677b6f
bash bench/corpus.sh                       # corpora/wikidata.bz2, SHA-256 82f65ace…
python3 -B research/composition-probes/x4-core-ms-ledger/stage.py CAND CAND/target/ledger-stage/qbase-l qbase
cd CAND/target/ledger-stage/qbase-l
RUSTFLAGS='--cfg arm_ew_full' cargo build --release --locked --example ledger --target-dir ../build
RUSTFLAGS='--cfg arm_ew_full --cfg ledger_off' cargo build --release --locked --example ledger --target-dir ../build-off
cd -; bash research/composition-probes/x4-core-ms-ledger/run.sh CAND/target/ledger-stage/build CAND/target/ledger-stage/build-off OUT 6 4
python3 -B research/composition-probes/x4-core-ms-ledger/score.py OUT
```

Run 1 predates arm H and the construct sub-timers. Run 2 used the final `stage.py` and
`driver.rs`. VM: 4-vCPU Intel Xeon guest at 2.30 GHz nominal, THP `madvise`, kernel 6.18.
