# x4-dig / limits — round 1 idea list (written before any timed data)

Lens: for each stage, the least work it must do, where v0.5.33 sits, and the gap.
Baseline v0.5.33 (3271d52f). VM: 4 vCPU Intel Xeon @ 2.10 GHz (2 MiB L2/core, 260 MiB L3),
rustc 1.99.1. One smoke run (default build, W=4) put the whole call at ~2,200–2,400 in-API
core-ms (user ~1,830, sys ~380–560) with stage thread-CPU: candidates 82, huff 238,
front_runs 225, construct 709 (pass1 219, finish 474), capture 220, finish_prog 887.

Floors used (VM, measured by `mb/prov.c` microbench, 4 threads over 838,800,784 B fresh
anonymous memory, 3 repeats):

| provisioning mode | core-ms |
|---|---:|
| 4 KiB first-touch (one byte per page) | 407–460 |
| full memset on fresh 4 KiB pages | 435–464 |
| MADV_POPULATE_WRITE, no store | 257–383 |
| THP (MADV_HUGEPAGE) + memset | 182–292 |
| second memset over provisioned pages (pure store) | ~95–130 |

So pure output stores are ~0.12–0.15 ns/B on this VM, while provisioning costs
~0.5 ns/B: provisioning is the stage furthest above its own floor in absolute core-ms,
*unless* the call cannot legally avoid the kernel's zero-fill (fresh `Vec` contract).

| # | mechanism | stage | best case (VM core-ms, % of ~2,300) | reasoning |
|---|---|---|---:|---|
| 1 | Pre-provisioned destination (oracle P*) | provisioning | 450–650 (20–28%) | ceiling for every provisioning mechanism; a single-shot showed 2,208→1,561 |
| 2 | Per-block `MADV_POPULATE_WRITE` of the block's interval before spelling | provisioning | 100–150 (4–6%) | batch population, one syscall per block instead of ~220 traps; zero-fill stays |
| 3 | Whole-destination THP (`MADV_HUGEPAGE`, arm H) | provisioning | 150–250 (7–10%) | microbench here cut 40%; the other VM's ledger saw 0 — re-measure here |
| 4 | Spelling at memcpy floor (oracle S*: copy reference bytes) | spell | 250–400 (11–17%) | spell ≈0.5 ns/B vs ~0.12–0.15 ns/B store floor |
| 5 | CRC skipped (oracle C*) | CRC | 70–270 (3–11%) | single-shot user fell 270 ms; PCLMUL floor ~0.03–0.05 ns/B ≈ 25–40 ms |
| 6 | Interleaved 3–4 stream PCLMUL CRC on 32 KiB tiles (or CRC in registers during spelling) | CRC | 40–200 | closes C* gap if CRC is far above PCLMUL floor |
| 7 | LONG words spelled by inline 32 B copies, no glibc `memcpy` call (6.83 M calls) | spell | 30–60 (1–3%) | call+dispatch overhead ~5–8 ns × 6.83 M |
| 8 | Literal runs as byte strings in the tape (1 B/literal, memcpy spelling) | capture+spell | 60–120 (3–5%) | 81.6% of codes are 1-byte literals; tape halves for them, 16-code mask loop skipped |
| 9 | Bit-parallel / SIMD block-magic candidate search | candidates | 60–75 (3%) | 82 core-ms for 47 MB = 1.7 ns/B vs ~0.1 ns/B scan floor |
| 10 | Huffman fused into MTF/RLE2 front (no symbol array round trip) | huff+front | 40–80 (2–3%) | ~108 M u16 symbols written then re-read |
| 11 | Front at run granularity (RUNA/RUNB runs expanded as counts, MTF per non-run symbol only) | front | 50–100 (2–4%) | front cost scales with symbols, floor scales with runs |
| 12 | Run-length LF inversion floor: counting-sort of run heads + tour, replacing endpoint/wiring/induction | construct | 300–500 (13–20%) | construct 709 ms over ~106 M runs = 6.7 ns/run; a bucketed LF over runs is ~1–2 ns/run |
| 13 | Capture-in-place when the block's destination offset is already known (spell during the tour, skip the u16 tape) | capture+spell | 80–150 (3–6%) | tape 212 MB written+read; prior qearly (#3604) saw no gain → low prior |
| 14 | Reuse already-provisioned worker scratch pages for destination via `mremap` | provisioning | 0 (by reasoning) | moved pages must be replaced by fresh zeroed pages in the scratch: zero-sum |
| 15 | Kernel zeroing avoided with `MAP_UNINITIALIZED`-style memory | provisioning | 0 | not available to unprivileged processes on standard kernels; out of scope |

Rank by best case: 1 (oracle), 4 (oracle), 12, 3, 5/6, 2, 13, 8, 11, 9, 10, 7, 14, 15.

Round 1 oracles (cheap, same binary, run-time switch): P* (1), S* (4), C* (5), plus the
two directly testable provisioning mechanisms 2 (POP) and 3 (THP). Idea 12 cannot be
supplied for free cheaply (the program would have to be cached per block); its ceiling is
the construct+capture share (~40%) and it is a multi-week algorithm, so it is listed, not
tested.
