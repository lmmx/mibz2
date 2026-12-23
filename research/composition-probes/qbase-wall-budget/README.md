# What sets the wall after the deferred tour

Investigation `decoder-composition--qbase-wall-budget`. VM census only: no i9 spend, no
production, release or queue change. Material: the #3612 Qbase production port at
`514ac11d6567bcfd052d1c0216389a8c47371017` (the 0.5.33 candidate route, unmerged) and the
frozen #3604 i9 bundle (`ac48ce9c7137`, batch-0001 SHA-256 `4e0abc31…a227`, verified).

## Question and falsifier

Qbase reached 146.76 ms (5.715 GB/s) for the complete contiguous `decode_parallel` call on
Wikidata ×4 (838,800,784 B) at ten unrestricted threads on the i9. The destination, 10 GB/s,
is about 84 ms. Is the remaining wall set by idle on the scan/placement critical path
(candidate scan, in-order destination assignment, the window, chain validation, tail), or
by the total work the ten workers perform?

Frozen before data: **the critical-path explanation is falsified if in-window idle plus
serial phases are below 10% of the call at W=10**, both in the frozen i9 rusage and in a
replay of the pool's exact discipline from measured per-block service times; it is
**supported** at 10% or more.

## Answer

**Total work sets the wall.** Scan, placement, validation and tail together cost about
3–5% at W=10. Reaching 84 ms at ten workers needs the per-byte work cut by about 43%, from
about 1.75 to 1.0 core-ns per output byte. Scheduling, early CRC and early length cannot
supply this on their own. The cut has to come from the four large terms in the table below.

### 1. The frozen i9 run is saturated

From the #3604 bundle, 16 samples per arm, the lower bound on parallelism inside the call is
(CPU − (wall − API)) / API, treating every span outside the call as one thread:

| Wikidata ×4, i9, 10 threads | stock | fused | qbase | qearly |
| --- | ---: | ---: | ---: | ---: |
| median API ms | 170.85 | 160.49 | 146.76 | 148.08 |
| in-call CPU / API, lower bound | 10.26 | 10.27 | 10.33 | 10.32 |

The attempt never runs more than ten threads (`MAX_WORKERS`, caller included). A bound at
or above 10 therefore leaves no measurable in-call idle. The excess above 10 means some
harness span outside the call used more than one thread, so the bound is loose, not violated.

### 2. Replay of the pool discipline

`analyse.py replay` simulates `Pool::take` exactly as at the pin. A ready front finish
takes precedence. Otherwise the next candidate is planned if it lies within
`window = 4·W`. Service times are the measured one-worker durations of all 1,724 candidates
(932 deferred-tour programs carry all the output; 792 small blocks cost about 4 ms in
total). The serial terms are scan/W, validation and truncation.

| W | epoch makespan ms | work/W ms | in-epoch idle | + serial ms | serial + idle share |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 4 | 415.9 | 415.5 | 0.12% | 12.3 | 3.0% |
| 8 | 208.7 | 207.7 | 0.46% | 6.7 | 3.6% |
| **10** | **166.9** | **166.2** | **0.45%** | **5.5** | **3.7%** |
| 16 | 105.3 | 103.9 | 1.34% | 3.9 | 4.8% |
| 20 | 84.2 | 83.1 | 1.36% | 3.3 | 5.1% |

These are VM service times from `raw/w1.jsonl`; the prefaulted set gives 5.5% at W=10. The
measured four-worker runs (`raw/w4.jsonl`, 5 reps) agree: take-wait 0.2–1.2% of epoch
capacity, serial phases 2.3–3.3% of the call. The longest single plan is 2.3 ms against a
166 ms epoch, so no block is long enough to become the critical path.

**Verdict on the scan/placement lead: falsified as a major lever** (3.7% < 10%). Its whole
removable value on the i9 is about 5 ms of the 63 ms gap.

### 3. Where the work goes (ns per output byte, one VM worker, median of 3)

Marks bracket each stage inside `Decoder::plan`, `Open::try_program`/`construct_capped`/
`finish_with`, `Program::capture` and `Program::emit`. `QWB_PREFAULT=1` touches the
destination before the epoch, outside the workers, so the fault share can be read off
`spell+fault` without changing anything else.

| stage | ns/B | share | W=4 inflation | removable part |
| --- | ---: | ---: | ---: | --- |
| Huffman read | 0.24 | 12% | +4% | instruction-bound |
| front (MTF/RLE2 runs) | 0.18 | 9% | +13% | instruction-bound |
| Open first pass (strips, out-queues) | 0.20 | 10% | +15% | construction |
| strip image order | 0.01 | 0.4% | | — |
| induction (endpoint dictionary) | 0.34 | 17% | +10% | construction, split below |
| wiring of links | 0.10 | 5% | +9% | link avoidance |
| exact edited length (`interval_rle`) | 0.02 | 1.2% | | already cheap |
| deferred tour (chase to page tape) | 0.16 | 8% | +24% | memory-latency bound |
| CRC tiles | 0.05 | 2.5% | +2% | near floor |
| spelling into the destination | 0.35 | 17% | ≈0% | about 3× the store floor |
| first-touch page faults (4 KiB) | 0.33 | 16% | grows | relocation is not removal |
| candidate scan (parallel /W) | 0.05 | 2.5% | | — |
| **total** | **≈2.0** | | | |

**Inside induction** (`induced_out_scratch_flat_with`, `raw/h1.jsonl.gz`, prefaulted, 3 reps,
all 932 programs marked): node build for both orders 0.06, **elimination 0.20** (10% of the
call), bottom assignment 0.007, and band sealing/inline dictionary 0.07 ns/B. The link family
comprises node build, elimination, wiring and the tour chase. Together they are about 0.51 ns/B,
or 26%. That is the most construction avoidance could remove if it skipped every link and kept
the output order some other way. Paired-gap's ceiling is elimination alone, about 10%.

Store floors on the same VM (`floor.c`): memcpy into prefaulted memory 0.12–0.14 ns/B,
non-temporal stores 0.06–0.07, fault-only touch 0.39–0.44 ns/B. Spelling therefore costs
about 0.2 ns/B more than the stores it makes. Prefaulting moves the fault cost into a
serial phase. Process system time stays at 0.31–0.33 s either way. A glibc
`hugetlb=1` (THP) destination cut the one-worker finish from 656 to 440–541 ms
(`raw/w1-thp.jsonl`), but four-worker runs were noisy (`raw/w4-thp.jsonl`). Provisioning is
#3478's mechanism and was not pursued here.

## Pricing the leads against 84 ms

With i9 work about 0.88× the VM per byte, the target needs about 0.75 ns/B removed from
about 1.75.

| lead | ceiling at full removal | reading |
| --- | ---: | --- |
| scan/placement critical path | ≤ 3.7% (≈ 5 ms) | falsified as a major lever |
| early CRC (skip or fuse the check) | ≤ 2.5% | cannot carry it; CRC must stay for malformed input |
| early length alone | ≤ 1.2% | an enabler only. Q3's earlier publication and direct spelling gave 1.0046 [0.9966, 1.0127] against qbase, because spelling and its stores do not vanish |
| tour chase / contraction of the walk | ≤ 8% (+ wiring 5%) | paired-gap/contraction must also cut induction to matter |
| **Open construction (first pass + induction + wiring)** | **32%** | largest single term; link and endpoint avoidance must start here |
| **destination write path (faults + spelling + CRC)** | **36%**, floor ≈ 0.1–0.15 ns/B | about 0.5 ns/B removable in principle: 2 MiB pages, spelling compute, NT stores with register-held CRC |
| Huffman + front | 21% | entropy-stage work; no new evidence here |

No single lead reaches 84 ms. Even a complete removal of the write path above its floor
(≈ −0.5 ns/B) leaves about 1.25 ns/B, or about 105 ms. Reaching the destination needs the
write path **and** roughly half the Open construction, or a construction-avoiding
representation that removes induction outright.

## Next decisive tests (for the release after 0.5.33)

1. **Elimination is the target inside induction** (0.20 ns/B, 10%; done above). A paired-gap or
   contraction port must be priced against the whole link family (26%), not against its own
   kernel. #3449's exploratory 7% on supplied strips is worth at most about 0.7–1.8% of the call.
   It needs a mechanism that also removes node build, wiring or the chase.
2. **Write path at the direct destination.** Pair (a) 2 MiB destination pages, the #3478
   mechanism re-pinned to the qbase direct route, against (b) unchanged 4 KiB pages, with
   W=10 system time and minor faults recorded. Separately, test spelling with non-temporal
   stores and CRC folded from the vectors as they are produced. Without it, the CRC must
   re-read uncached output.
3. **Falsifier to keep:** any lead claiming more than its ceiling above is mis-measured. Keep the
   qbase arm (#3604) as the control. The replay must stay below 10% serial+idle for any
   change to the pool, window or placement.

## Reproduction

```sh
python3 research/composition-probes/qbase-wall-budget/stage.py 514ac11d6567bcfd052d1c0216389a8c47371017 /tmp/qwb
(cd /tmp/qwb && cargo build --release --example qwb)
/tmp/qwb/target/release/examples/qwb corpora/wikidata.bz2 4 1 3 > w1.jsonl   # one worker
QWB_PREFAULT=1 /tmp/qwb/target/release/examples/qwb corpora/wikidata.bz2 4 1 1 >> w1-pre.jsonl
python3 research/composition-probes/qbase-wall-budget/analyse.py census w1.jsonl
python3 research/composition-probes/qbase-wall-budget/analyse.py fine w1.jsonl
python3 research/composition-probes/qbase-wall-budget/analyse.py replay w1.jsonl 4 8 10 16 20
```

`corpora/wikidata.bz2` is `bench/corpus.sh`'s corpus (SHA-256 `82f65ace…9915`). The driver
checks once per process that the attempt is accepted and byte-identical to `mibz2::decode`
on all four copies.

Raw records (`raw/*.jsonl.gz`, read directly by `analyse.py`): `w1`/`w4` are the coarse census; `f*` add the build/length/chase/CRC
marks; `g*` add the first-pass/strip/induction split; `h1` splits induction (nodes, elimination, bottoms, sealing); `-pre` is the prefaulted destination;
`-thp` is glibc `hugetlb=1`. The machine is a 4-vCPU Intel Xeon VM at 2.10 GHz with AVX2,
BMI2 and CLMUL, THP set to `madvise`, and glibc 2.39. Each heavy step held the host-local
lock `/tmp/mibz2-heavy.lock`.
