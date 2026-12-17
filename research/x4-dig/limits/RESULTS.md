# x4-dig / limits — results

Lens 8 of 8 (limits). Run 20261217T204856Z-ac351a. Research only: no src/ edits on master,
no i9 or queue spend. Branch `research/x4-dig-limits`.

## Pins and method

- Baseline: `git archive v0.5.33` (3271d52f66). `stage.py` copies it, adds the
  x4-core-ms-ledger thread-CPU timers (adapted to v0.5.33's `plan`/`try_program`/`finish`),
  and adds run-time arm switches (`mibz2::limits`, env `LIMITS_MODE`; `LEDGER_THP`).
  Every arm is the same binary per build; only the environment differs.
- Driver: `driver.rs` (`examples/ledger.rs` in the stage) calls the direct whole-output route
  (`placed::contiguous::budget::attempt_budget`, which `decode_parallel` takes on the i9; its
  i9-only admission declines on this VM). It checks one attempt against
  `mibz2::decode_parallel` before timing, and **every timed call's output against it byte
  for byte** (outside the timing). In-API core-ms = getrusage user+sys around the call.
- Corpus: 4 × `corpora/wikidata.bz2` (x1 SHA-256 82f65ace…29915), 838,800,784 B decoded.
- Host: 4 vCPU Intel Xeon @ 2.10 GHz (2 MiB L2/core, 260 MiB L3; VPCLMULQDQ present),
  rustc 1.99.1, Linux 6.18. THP `madvise` mode.
- Builds: default `cargo build --release`, and JCC-32B
  (`-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp`).
- `run.py`: 7 outer rounds, arm order rotated per round, one process per arm per round,
  3 calls per process, call 0 discarded, process median of calls 1–2; ratios are
  geometric means of per-round paired ratios against arm L, with [min, max].
- W = 4 workers.

## Round 1 — ceilings for the writing side (provisioning, spelling, CRC)

Floors (microbench `mb/prov.c`, 4 threads, 838,800,784 B fresh anonymous memory): 4 KiB
first touch 407–460 core-ms; MADV_POPULATE_WRITE 257–383; THP + memset 182–292; a second
memset over already-provisioned pages ~95–130 (pure store floor ≈ 0.12–0.15 ns/B).

Arms (one binary, run-time switch):
- **P\*** oracle: the destination is allocated and every page written before the call
  (outside the timing); the call takes it instead of `alloc_zeroed`.
- **S\*** oracle: each program block's finish becomes a `memcpy` of the reference bytes
  into its interval (from DRAM: the reference is 838 MB) with the same 32 KiB tile CRC.
- **C\*** oracle: program finish skips the CRC (and the check).
- **POP** mechanism: `MADV_POPULATE_WRITE` over each block's interval just before finish.
- **THP** mechanism: `MADV_HUGEPAGE` on the destination interior (ledger arm H).

Raw: `results/r1-ceilings-w4.jsonl`, score: `results/r1-ceilings-w4.score.txt`.

| arm | default core-ms (median) | default core ratio gm [min,max] | JCC-32B core-ms | JCC-32B core ratio gm [min,max] | wins (def/JCC) |
|---|---:|---|---:|---|---|
| L | 1904.7 (user 1550, sys 395) | — | 1947.0 (user 1540, sys 391) | — | — |
| P\* | 1529.8 (sys 19) | **0.788** [0.700, 0.885] | 1531.7 | **0.804** [0.760, 0.878] | 7/7, 7/7 |
| S\* | 1877.3 (user 1342, sys 518) | 0.941 [0.817, 1.026] | 1862.8 | 0.968 [0.846, 1.117] | 4/7, 4/7 |
| C\* | 1843.3 | 0.944 [0.830, 1.035] | 1847.1 | 0.984 [0.837, 1.155] | 4/7, 4/7 |
| POP | 1844.8 (sys 333) | 0.945 [0.823, 1.153] | 1923.8 | 1.014 [0.910, 1.172] | 5/7, 4/7 |
| THP | 1869.9 (sys 314) | 0.968 [0.887, 1.028] | 1817.4 | 0.966 [0.869, 1.067] | 5/7, 4/7 |

API wall ratios track core ratios (P\* 0.796 / 0.812).

Reading:
- **Provisioning is the largest single gap on this VM: ~20% of in-API core-ms (both
  builds, 7/7).** P\* removes ~375–415 core-ms, almost all of it sys (395 → 19).
- The legal provisioning mechanisms recover little of it: THP removes ~99% of faults yet only
  ~80 ms of sys (395 → 314); batched POPULATE ~60 ms of sys, and neither holds as a gain under
  JCC-32B beyond noise. So on this guest the cost is the kernel's zero-fill rate (~2.7 GB/s
  per core, vs ~8 GB/s for a user memset over provisioned pages), not trap count. A fresh
  `Vec` must be zero-filled; that zero-fill is the floor the contract imposes. Only recycled
  memory (caller-owned destination, #3634) avoids it.
- **Spelling and CRC are near enough to their floors to fail the 10% bar**: S\* replaces
  spelling by the ideal copy and gains ≤6% (default) / ≤3% (JCC-32B), with sys rising
  (+120 ms: the DRAM-sourced copy competes with the fault path). C\* removes the whole CRC
  and gains ≤6% / ≤2%. Ideas 4, 5, 6, 7 (spelling/CRC family) are killed by ceiling.
- The writing side outside provisioning therefore holds less than ~10%; the 10% must come
  from construction (construct+capture ~40% of worker CPU) or the reading front (~20%).

## Round 2 — the reading front against its floor

Surprise carried from round 1: once provisioning is set aside, the writing side is near its
floor, so the remaining room must be in reading or construction. Round 2 counts the
reading front's work and supplies it free.

Work counts (Wikidata ×4, from the cache recorder): **932 program blocks, 99,883,084 Huffman
symbols, 65,283,736 run records (u16 `byte<<8|len`, cut at 255)**; the census of #3630 gives
106.27 M tape codes (m) and 838.8 M output bytes.

Arm **F\*** (oracle): a warm-up call records each program block's front output (records,
counts, flags, n, orig_ptr, CRC, end bit) keyed by its *bit offset* (so the four copies are
never shared); in the timed call each program block copies its records in (charged: a
`Vec<u16>` copy of ~130 MB in total) and skips Huffman and MTF/RLE2. **PF\*** = F\* + P\*.

Raw: `results/r2-front-w4.jsonl`, score `results/r2-front-w4.score.txt` (n = 7 paired rounds).

| arm | default core-ms | default ratio gm [min,max] | JCC-32B core-ms | JCC-32B ratio gm [min,max] | wins |
|---|---:|---|---:|---|---|
| L | 2035.9 | — | 1941.6 | — | — |
| F\* | 1605.8 | **0.778** [0.706, 0.844] | 1597.2 | **0.841** [0.751, 0.890] | 7/7, 7/7 |
| PF\* | 1280.3 | 0.614 [0.565, 0.651] | 1329.6 | 0.660 [0.549, 0.723] | 7/7, 7/7 |

Stage thread-CPU medians of L (default / JCC-32B): huff 221 / 211, front 185 / 165,
construct 618 / 577 (pass 1 188 / 168, finish 418 / 397), capture 196 / 183,
finish_prog 746 / 722, candidates 49 / 45.

Where each reading stage sits against its floor:
- Huffman: 211–221 ms / 99.9 M symbols = 2.1–2.2 ns = **4.4–4.6 cycles/symbol** at 2.1 GHz.
  The shipped decoder already takes up to three symbols per lookup with the refill off the
  shift chain. A single bit stream is latency-bound at one lookup (load + shift, ~6 cycles)
  per 1.5–2 symbols, so the single-stream floor is ~3 cycles/symbol: gap ~70 ms (≈3.5%).
  Breaking the chain needs a second independent stream per core (two blocks interleaved,
  dead-end #96 STOP).
- MTF/RLE2 front: 165–185 ms = 1.7–1.85 ns/symbol, **2.5–2.8 ns per record**. The
  irreducible serial work is one move-to-front per record (65.3 M); at ~2 cycles/record the
  floor is ~60 ms: gap ~110 ms (≈5.5%). Its AVX2 kernel already has a long dead-end record
  (#57, #61).
- Together the gap to floor is ~180 ms ≈ **9% of in-API core-ms**, split across two stages
  that each have extensive STOP records. The ceiling of the *whole* stage pair (16–22%) is
  only reachable by not doing the work at all, and the run records it produces are exactly
  what construction needs. No mechanism found here removes the front; this lens records the
  ~9% floor gap, not a candidate.

## Round 3a — spelling and CRC with provisioning removed

Round 1's S\* raised sys by ~120 ms (the DRAM-sourced copy competes with the kernel's
zero-fill), muddying the spelling ceiling. Round 3a repeats S\* and C\* on top of P\*, so no
fault happens inside the call. Control = P\*. Raw `results/r3-spell-w4.jsonl`, score
`results/r3-spell-w4.score.txt` (n = 7).

| arm (all on P\*) | default core ratio vs P\* gm [min,max] | JCC-32B | wins | finish_prog thread-CPU (def / JCC) |
|---|---|---|---|---:|
| P\* (control) | — | — | — | 389 / 363 |
| P\*+C\* (no CRC) | 0.970 [0.798, 1.122] | 0.961 [0.873, 1.035] | 4/7, 5/7 | 330 / 326 |
| P\*+S\* (spell → memcpy of reference from DRAM) | **0.862** [0.756, 0.944] | **0.890** [0.825, 0.949] | 7/7, 7/7 | 184 / 188 |
| P\*+S\*+C\* | 0.869 [0.743, 1.055] | 0.866 [0.780, 0.937] | 6/7, 7/7 | 149 / 156 |

Reading:
- With faults gone, the program writer costs 363–389 ms thread-CPU: CRC ~35–60 ms
  (0.04–0.07 ns/B), spelling ~330 ms (**0.39 ns/B, 3.1 ns ≈ 6.5 cycles per tape code**).
- A copy of the same bytes from DRAM costs ~150 ms (0.18 ns/B), the store floor
  ~100–130 ms (0.12–0.15 ns/B). **Spelling's gap to the copy floor is ~180 ms thread-CPU,
  9–11% of the full call's in-API core-ms** (11–14% of the provisioning-free call). It is the
  largest user-mode gap with a well-defined floor on the writing side.
- But 6.5 cycles per code is already ~0.8 cycles per output byte, the class of the best LZ77
  decoders (which also expand short dictionary references); no known dictionary expander
  runs at memcpy speed with 81.6% one-byte codes. #3630's five writer rewrites (A, B, C, D, R)
  all lost to JCC-aligned Q. The 9–11% is a ceiling with no known mechanism, not a lead.
- CRC is 3–4% of the provisioning-free call (both builds within noise): killed by ceiling.

## Round 3b — construction and the tour against a walk floor

Construction cannot be supplied free cheaply (the program would have to be cached per
block), and its share (~40%) is already known. The limits question is its floor. Measured
(arm `Pchase` = P\* + an extra 8-lane pure walk over each block's real `links` array inside
capture, timed separately and excluded below; 3 paired rounds × 2 builds, raw
`results/r3-chase-w4.jsonl`):

| piece | default / JCC-32B thread-CPU ms | per unit |
|---|---:|---|
| tape codes m (= links) | 106,270,324 | — |
| construct pass 1 (OutQ fill) | 163 / 166 | 2.5 ns per run record (65.3 M) |
| construct finish (endpoints, wiring, induction) | 380 / 382 | 3.6 ns per link |
| capture: `edited_length` | 20 / 20 | 0.19 ns per link |
| capture: record (tour + page tape), = capture − walk − edited_length | ~151 / ~151 | 1.42 ns per link |
| **floor proxy: 8-lane pure walk over the same links** | **91 / 92** | **0.85 ns ≈ 1.8 cycles per link** |

Reading:
- The capture tour is within 1.6× of a pure latency-hidden walk on its own data: gap
  ~60 ms ≈ 3%. Killed by ceiling.
- Building the links (pass 1 + finish, ~545 ms, ~27% of the call) is the largest user-mode
  term and the one furthest from any simple floor: at ~2 cycles per produced link plus a
  counting-sort pass over the records, a builder would cost ~150–200 ms, leaving a
  **~350–400 ms (17–20%) theoretical gap**. But the work is not a sort: the links are the
  coarsest LF-stable partition of the runs, which Open computes by endpoint induction. The
  best-known alternative (per-row LF, Segmented: ~4.7 ns per row, ~3.9 s for 838.8 M rows) is
  ~7× slower, and #3627/#3629's attempts to shrink m before building lost on discovery cost.
  This lens can price the gap; it has no mechanism for it.

## Round 3c — W = 1 (per-byte work without four-way contention)

Raw `results/r3-w1.jsonl`, score `results/r3-w1.score.txt` (n = 7 paired rounds, 1 timed
call per process after a warm-up call).

| arm | default core-ms | default ratio gm [min,max] | JCC-32B core-ms | JCC-32B ratio gm [min,max] | wins |
|---|---:|---|---:|---|---|
| L | 1798.8 (user 1422, sys 374) | — | 1805.2 | — | — |
| P\* | 1459.8 | 0.818 [0.798, 0.851] | 1472.4 | 0.818 [0.764, 0.892] | 7/7, 7/7 |
| F\* | 1393.6 | 0.771 [0.731, 0.821] | 1358.7 | 0.764 [0.702, 0.820] | 7/7, 7/7 |
| P\*+S\* | 1283.1 | 0.708 [0.617, 0.801] | 1276.5 | 0.723 [0.665, 0.832] | 7/7, 7/7 |

Single-worker in-API work is ~1,800 core-ms against ~1,950–2,035 at W = 4: four-way
contention adds 8–11%, almost all of it in the cache-sensitive stages (front +23%,
pass 1 +19%, finish +14%, capture +28%, program writer +10%; Huffman +0%). On the i9
(256 KiB L2 per core, 20 MiB L3 shared by ten workers) that contention term may be larger
than on this VM (2 MiB L2, 260 MiB L3); it is not measurable here.

## Stage floor table (VM, W = 4, default build; thread-CPU or core-ms of a ~1,950–2,035 core-ms call)

| stage | measured | floor used | gap | % of call | mechanism in hand |
|---|---:|---|---:|---:|---|
| page provisioning | 375–415 (sys) | zero-fill at user-memset speed ~100 | ~300 | 15–20 | none legal under the fresh-`Vec` contract (THP 3%, POPULATE ≤3%) |
| construct: link build (pass 1 + finish) | ~545 | counting pass + ~2 cycles/link ≈ 150–200 | ~350–400 | 17–20 | none (best-known alternative is 7× slower) |
| spelling | ~330 (prefaulted) | DRAM-sourced copy 150 / store 100–130 | ~180–230 | 9–11 | none beyond #3630's STOP arms |
| Huffman | 211–221 | ~3 cycles/symbol single stream | ~70 | 3.5 | dead-ends #17, #96 |
| MTF/RLE2 front | 165–185 | ~2 cycles/record | ~110 | 5.5 | dead-ends #57, #61 |
| capture (tour + edited length) | ~170 | 8-lane walk 91 + 20 | ~60 | 3 | — |
| CRC | 35–60 | 3-way PCLMUL ~20–25 | ~30 | 1.5–3 | killed by ceiling |
| candidates | 45–50 | 47 MB scan ~5 | ~40 | 2 | killed by ceiling |
| W = 4 contention (vs W = 1) | +150–230 | W = 1 | 150–230 | 8–11 | untested; i9 cache sizes differ |

## Summary for ranking

Ceilings are in-API core-ms removed as a share of the control's, geometric mean of n = 7
paired rounds, VM W = 4 unless stated; "default / JCC-32B".

| idea (one line) | measured ceiling | paid result | cost that killed it | what could still be wrong | i9 test it deserves |
|---|---|---|---|---|---|
| Destination provisioned before the call (oracle P\*) | **21.2% / 19.6%** (W = 1: 18.2% / 18.2%), 7/7 | — (oracle) | — | VM zero-fill (~2.7 GB/s per core) is probably inflated by host-side page backing; the i9 share may be ~8% | a P\* oracle arm beside stock in a paired x4 run that records user/sys/minflt (the #3478 registration), to price provisioning on bare metal |
| Whole-destination THP (`MADV_HUGEPAGE`, library-level arm H) | inside P\* | **0.968 / 0.966** (3%) | kernel zero-fill rate: faults −99%, sys only 395 → 314 ms | on bare metal the trap share may be larger, so THP could gain more there | #3478's run (already registered) answers it |
| Per-block `MADV_POPULATE_WRITE` before finish | inside P\* | 0.945 / **1.014** | same zero-fill; batching traps saves ≤60 ms sys and does not hold under JCC-32B | — | none |
| Huffman + MTF/RLE2 front supplied free (oracle F\*) | **22.2% / 15.9%** (W = 1: 22.9% / 23.6%), 7/7 | not prototyped | the reachable part is the floor gap, ~9% (Huffman 4.4 cycles/symbol vs ~3; front 5.5 cycles/record vs ~2), below 10% and split over two stages with STOP records | floors are estimates (no PMU on this VM) | none |
| Spelling at copy speed (oracle S\*, on P\*) | **13.8% / 11.0%** of the provisioning-free call (W = 1: 13.4% / 11.6%); ≈9–11% of the full call | not prototyped | no mechanism: spelling already runs at ~0.8 cycles/byte (LZ77-decoder class); #3630's five rewrites lost to JCC-aligned Q | a DRAM-sourced copy is a loose floor (true store floor ~30% lower) | none until a mechanism exists |
| CRC skipped (oracle C\*, on P\*) | 3.0% / 3.9% (noise-level) | — | ceiling below 10% | — | none |
| Capture tour at walk speed | ~3% (151 ms vs 91 ms 8-lane walk) | — | ceiling below 10% | — | none |
| Construction link build at a counting/walk floor | ~17–20% theoretical (545 ms vs ~150–200) | not prototyped | no known mechanism; Open is already the fastest known inverter for these blocks | the floor ignores that the links are an LF-stable partition, not a sort | none until a mechanism exists |

Untested ideas, ranked by best case:
1. Construction link build towards a ~2-cycle-per-link floor (17–20% theoretical; needs a new
   algorithm).
2. Per-worker working-set reduction for the i9's 256 KiB L2 / 20 MiB shared L3 (W = 4
   contention here is 8–11% of core-ms, concentrated in front, construction and capture;
   ten workers' ~2–3 MiB block working sets would fill the i9 L3). i9 test: x4 in-API core-ms
   at 1, 5 and 10 threads on 0.5.33, to see whether per-worker work grows with occupancy.
3. Capture straight into the destination when the block's offset is already known (3–6%;
   #3604's qearly saw none).
4. Literal runs as byte strings in the page tape (3–5%).
5. MTF/RLE2 front at run granularity (2–4%).
6. Huffman fused into the front, no symbol array (2–3%).
7. SIMD block-magic candidate scan (≤2.5%: measured candidates 45–50 ms).
8. LONG words by inline 32 B copies instead of `memcpy` calls (#3630's suggested next step;
   1–3%).
9. `mremap` of provisioned scratch pages into the destination; `MAP_UNINITIALIZED`: 0 by
   reasoning (zero-sum, unavailable).

Not admissible, recorded as a trap: the x4 corpus is four identical copies, so any
per-block cache or dedup keyed by content would share work across copies. The F\* oracle here
is keyed by bit offset and never shares.

**Lens verdict.** Measured against floors, only two terms exceed 10% of in-API core-ms:
page provisioning (15–21% on this VM, contract-bound; the legal mechanisms recover ≤3%) and
the construction link build (~17–20%, theoretical, no mechanism). Spelling sits at the 10%
line with no mechanism. Every other stage is within ~2× of its floor and individually below
5%. On this evidence no single limits-lens mechanism reaches 10% on the VM; the bare-metal
provisioning price (the P\* arm on the i9) is the one measurement that could change that.

## Reproduce

```sh
S=$(mktemp -d); git archive v0.5.33 | tar -x -C $S/v533 --one-top-level   # or mkdir + tar -x -C
bash bench/corpus.sh                                    # corpora/wikidata.bz2 (needs lbzip2)
python3 -B research/x4-dig/limits/stage.py $S/v533 $S/L
(cd $S/L && cargo build --release --example ledger --target-dir $S/tgt-L)
(cd $S/L && RUSTFLAGS="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp" \
   cargo build --release --example ledger --target-dir $S/tgt-J)
cd research/x4-dig/limits
python3 -B run.py results/X.jsonl default=$S/tgt-L/release/examples/ledger,jcc32=$S/tgt-J/release/examples/ledger \
   7 3 4 "L=" "Pstar=LIMITS_MODE:1" "Fstar=LIMITS_MODE:64" "PSstar=LIMITS_MODE:5" "THP=LEDGER_THP:1"
python3 -B score.py results/X.jsonl [CONTROL]
```

`LIMITS_MODE` bits: 1 P\*, 2 POP, 4 S\*, 8 C\*, 16 whole-destination POPULATE at allocation
(serial; not scored), 64 F\* (records via a warm-up call with bit 32), 128 the 8-lane walk
floor in capture. `LEDGER_THP=1` is arm H. `mb/prov.c` is the provisioning microbench
(`gcc -O2 -pthread mb/prov.c -o prov; ./prov MODE THP THREADS`).
