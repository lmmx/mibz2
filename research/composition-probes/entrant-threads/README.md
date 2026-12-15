# Concurrent first discovery on real threads

Append-only investigation record, `decoder-composition--entrant-threads`, 13 December 2026. [Frozen plan](PLAN.md), pushed as `1a7cf85252` on `research/entrant-threads` before any timing. Local 4-vCPU VM only. No i9 run, queue entry or production claim.

**Question.** [The independent reference](../entrant-independent-reference/README.md) reproduced Persistent III's concurrent first discovery (`convergence.md` at `9988f73a`) exactly, in abstract slots. When real threads run the same lane machine and pay for publication, waiting and copies, how much of the model's speedup survives?

## Apparatus

[threads.cpp](threads.cpp) includes the reference's `ref.cpp` unchanged for parsing, the inverse BWT, strip construction and cut choice. These run outside the clock, together with each path's output offset. They took about 18 s, which stays an unpriced acquisition cost. Inside the clock, each lane takes a path from an atomic counter and writes it straight into the final output in final orientation.

* A primitive is a `memset` of the strip's word.
* Opening a body is a CAS on a per-strip state byte.
* Closing publishes the exit row, offset and length, then makes a release store.
* A lane that meets an open body spins with `pause` on an acquire load.
* A reuse is a `memcpy` of the published bytes from the output itself.

Memo resets and a barrier at each of the 431 blocks are charged too. Arm **N** is the plain serial walk from the primary. **E1, E2, E4** are the lane machine at stride 256 on 1, 2 and 4 threads. Attempts 2 and 3 add **IK**, **MtxK** and **QtxK** (below) to the same file.

**Correctness.** Whole-output SHA-256 equals the pinned answer `3f075e30…cdaf` for N, E4 and the diagnostic B4. In every timed decode, every block CRC was recomputed from the output. The threaded run performed 1,969,838 opens and 5,413,897 reuses, exactly the one-cut model's closes and reuses. So real interleavings called the same set of bodies, as the theorem says they must. A ThreadSanitizer build of E4 is reported [below](#threadsanitizer).

**Model prediction** ([model.txt](model.txt)), stride 256: R₁ = 22,574,973 rounds, R₂ = 11,395,655, R₄ = 5,840,969. The predicted speedups are 1.981× and 3.865×.

## Attempt 1 · frozen readout

[Raw](run1.txt), [readout](run1-stats.txt) from [stats.py](stats.py). Host: Xeon @ 2.10 GHz, 4 vCPU, GCC 13.3, `-O2 -march=native`. 12 shuffled rounds.

| Arm | Median wall, Wikidata ×1 |
| --- | ---: |
| N, serial row walk | 6,984 ms |
| E1 | 1,655 ms |
| E2 | 1,023 ms |
| E4 | 610 ms |

| Contrast | Median | 3rd / 10th of 12 |
| --- | ---: | --- |
| **ρ₄ = (E1/E4)/(R₁/R₄)** | **0.716** | 0.672 / 0.737 |
| ρ₂ | 0.822 | 0.772 / 0.857 |
| Speedup E1/E4 (model 3.865) | 2.765 | 2.598 / 2.849 |
| Speedup E1/E2 (model 1.981) | 1.628 | 1.529 / 1.698 |
| E4/N | 0.086 | 0.083 / 0.089 |
| E1/N | 0.234 | 0.226 / 0.255 |

**Frozen verdict, primary: PARTIAL.** Four real lanes achieve about 72% of the model's slot speedup. The median is below the 0.80 needed for REALISED and above the 0.60 that would mean NOT REALISED. Two lanes achieve 82%. The median wait count is 7,934 episodes and 2.33 M `pause` iterations per decode at four lanes, and 2,429 and 0.87 M at two.

**Secondary: FASTER** for both E4/N and E1/N. Read this narrowly. N walks every one of about 190 M rows through a cache-missing strip lookup, so it is a weak baseline. Most of the E1/N gain is memoisation: 22.5 M actions replace the row walk, and 194.6 MB of reuse is copied by `memcpy`. Concurrency is not the source.

## Diagnosis after the freeze (not a verdict)

**Where the shortfall lies.** I added a block-parallel arm **B4** after the frozen run: four threads, each running the one-lane machine on whole blocks taken from a counter, with no sharing inside a block. Same work, same build, 12 rounds ([raw](diag-b4.txt)):

| Contrast | Median | 3rd / 10th |
| --- | ---: | --- |
| E1/B4, what this host gives four independent lanes | 3.745 | 3.535 / 3.875 |
| E1/E4 | 2.859 | 2.777 / 2.969 |
| E4/B4 | 1.311 | 1.266 / 1.400 |

The host delivers about 94% of four lanes when they share nothing. Memory bandwidth and VM contention therefore explain only a small part of ρ₄ ≈ 0.72. Most of the gap is inside the block. Two causes are likely, and they are not separated here:

* Waiting, with 2.3 M spins at about a hundred cycles each.
* The lockstep model's equal-cost slots, where in practice a reuse can copy a long body while another lane issues a one-byte primitive.

**Absolute scale.** These are context figures, measured after the freeze ([stock-context.txt](stock-context.txt)). The stock decoder runs the *whole* pipeline from the compressed file in about 0.59 s (`bzcat 1`) and 0.24 s (`bzcat 4`) on this VM. Even with its strips supplied free, the lane machine takes 1.6 s on one thread and 0.58 s on four. This apparatus spends about 72 ns per action, mostly on dependent strip lookups and small `memset` calls. It is a straightforward implementation, not a tuned kernel. Within-block concurrency is real but partial. To matter, the per-action cost needs to fall by several times *and* an issuer needs to produce the strips during acquisition. Neither is shown here.

## ThreadSanitizer

A `-fsanitize=thread -O1` build ran E4 on the whole pin: no report, exit 0, every block CRC exact, the same 1,969,838 opens and 5,413,897 reuses ([tsan.txt](tsan.txt)). One run under one set of interleavings; not a proof of race freedom. The memo fields are plain stores published by the release store of the state byte and read only after an acquire load that sees it.

## Attempt 2 · interleaved lanes on one thread

Frozen in [PLAN.md](PLAN.md) at `76a105d4a9` before its timing, as a distinct rescue aimed at the per-action cost that attempt 1's diagnosis exposed. One thread runs K lanes in the model's own lockstep rounds. Each action is two phases: load `strip_of[x]` and prefetch the strip record and memo, then act. Waiting is one lost round. This is the model executed literally, on one core, with its rounds used to hide memory latency (the trick the production Cells kernel uses). Strip records are packed into 16 bytes with the cut flag folded in, and one-byte words are stored directly. [Raw](run2.txt), [readout](run2-stats.txt):

| Arm | Median wall | vs E1, median [3rd, 10th] |
| --- | ---: | --- |
| E1 | 1,643 ms | |
| I1 | 1,548 ms | 0.957 [0.918, 0.972] |
| **I8** | **686 ms** | **0.421 [0.409, 0.430]** |
| I16 | 691 ms | 0.416 [0.396, 0.433] |

**Frozen verdict: GAIN.** Eight interleaved lanes take 42% of E1's time on one thread. Packing alone (I1) gives 4%, so nearly all the gain is memory-level parallelism across the lanes. Sixteen lanes are no better than eight. As unpaired context ([stock-context2.txt](stock-context2.txt)), the stock decoder's *entire* one-thread pipeline from compressed input took 553–633 ms. With strips supplied, I8 now costs about what the stock decoder pays for everything, down from 2.8 times as much.

## Attempt 3 · threads × interleaved lanes

Frozen at `a994198c13` before its timing. **M4x8**: four threads each run eight interleaved lanes on the *same* block. A lane meeting any open body yields one round instead of spinning, and a thread with nothing to do executes one `pause`. **Q4x8**: four threads each run I8 on *whole* blocks, sharing nothing inside a block. Model: R₈/R₃₂ = 2.7227. [Raw](run3.txt), [readout](run3-stats.txt):

| Arm | Median wall |
| --- | ---: |
| I8 (one thread) | 685 ms |
| M4x4 | 308 ms |
| **M4x8** | **285 ms** |
| **Q4x8** | **183 ms** |

| Contrast | Median | 3rd / 10th |
| --- | ---: | --- |
| **M4x8/Q4x8** | **1.565** | 1.510 / 1.612 |
| ρ = (I8/M4x8)/(R₈/R₃₂) | 0.886 | 0.855 / 0.924 |
| M4x4/Q4x8 | 1.719 | 1.662 / 1.801 |
| Q4x8/I8 | 0.263 | 0.253 / 0.272 |

**Frozen verdicts. Primary: LOSES. Secondary: REALISED.** With waits made non-blocking, 32 real lanes on four threads achieve 89% of the model's speedup over eight lanes, against 72% for four spinning lanes in attempt 1. Spinning, not the model's equal-cost slots, carried most of attempt 1's loss. But sharing a block still costs 1.56 times as much as handing each thread its own blocks. Q4x8 reaches 3.8 times I8 on four vCPUs. As unpaired context ([stock-context3.txt](stock-context3.txt)), the stock `bzcat 4` whole pipeline took 215–235 ms here, against Q4x8's 183 ms for expansion alone with strips supplied.

## Conclusion and handoff

The theorem's structural promises carry into real threads. Every interleaving called the same bodies, nothing deadlocked, and the output was exact. How much of the model's speedup survives depends on how lanes wait:

* **Spinning** lanes realise 72% of it at four lanes.
* **Yielding** lanes, interleaved for memory-level parallelism, realise 89% at 32 lanes on four threads.

Interleaving matters more than either. Eight lockstep lanes on one core cut the per-action cost 2.4 times, to about the stock decoder's whole one-thread cost.

On this 431-block input, block-level parallelism of the same kernel is still 1.56 times faster than sharing a block across threads, because sharing pays CAS, publication, barriers and the model's own extra slots. Concurrent first discovery's distinctive use is therefore not throughput on many blocks. It is the lockstep, latency-hiding single-core schedule it implies, and it matters where blocks are fewer than cores or one block's latency binds. None of these figures pays for the strips: about 18 s of untimed preparation here (entropy decoding, inverse BWT and strip derivation through the reference's slow front end) stands in for an issuer that would have to produce them during acquisition. That is the open question that decides whether any of this is a decoder.

Handoff (nothing started, no hold kept):

1. **The decisive acquisition question.** Can the weighted strips (runs of L split by translation and emitted word) be produced from the MTF/RLE2 output at a cost comparable to building the stock decoder's LF table? Until that is priced, Q4x8's 183 ms is not comparable to the stock decoder's 226 ms.
2. **Interleaved lanes as a kernel idea in their own right.** I8 expands with eight lockstep lanes per core over strips rather than rows: 22.5 M actions in place of 190 M row steps. This could be compared, on one block at a time, against the production Cells inverse given the same supplied L column, which is a cheaper and more direct test than the full issuer.
3. No i9 run is justified by these VM figures alone.

## Reproduce

From the repository root, with `corpora/wikidata.bz2` built and checked as in [the reference record](../entrant-independent-reference/README.md#reproduce). This container had no `lbzip2`, so a `bzip2 -dc FILE` shim stood in for that one cross-check, and the corpus SHA-256 matched the pin. The final `threads.cpp` builds every arm. Attempts 1 and 2 ran on builds of the same file frozen at `1a7cf85252` and `76a105d4a9`, and their kernels are unchanged since.

    g++ -std=c++20 -O2 -march=native -pthread -o target/entrant-threads research/composition-probes/entrant-threads/threads.cpp
    target/entrant-threads corpora/wikidata.bz2 dump E4 /tmp/e4 && sha256sum /tmp/e4   # 3f075e30…cdaf
    target/entrant-threads corpora/wikidata.bz2 model 4 256
    target/entrant-threads corpora/wikidata.bz2 time 12 1213 N,E1,E2,E4     # attempt 1; stats.py run1.txt
    target/entrant-threads corpora/wikidata.bz2 time 12 1215 E1,I1,I8,I16   # attempt 2; stats2.py run2.txt E1
    target/entrant-threads corpora/wikidata.bz2 time 12 1216 I8,M4x8,M4x4,Q4x8  # attempt 3

## Addendum · what an issuer would have to pay (analysis for the handoff, no new measurement)

This is written after the merge, to make handoff item 1 exact. The supplied preparation above was the reference's slow front end. It does not show what acquisition costs. Splitting it by what each supplied object depends on:

* **Strips need almost nothing beyond L.** [The reference's partition record](../entrant-independent-reference/README.md#how-the-strip-partition-was-identified-all-attempts-retained) found 15,148,121 strips from L-runs alone with the primary peeled, against 15,148,124 under the full key. A strip's translation is `C[c] + rank_c(start) − start`, so one linear pass over L (run starts plus per-letter running counts) gives every strip and its delta. The stock decoder's LF/T construction pays this same kind of pass. Only the full key's split by emitted word needs text context: whether a row's text position is an RLE1 count depends on the letters before it along LF, and in long runs on the greedy parse phase. The reference took these flags from a complete inversion. An issuer should avoid them. Lanes emit raw L letters, the pre-RLE1 text of exactly one byte per row, and the stock RLE1 and CRC pass follows. That keeps the strips computable from L alone, at the cost of an RLE1 pass the stock decoder already makes.
* **Output placement is the circular cost.** Each path's output offset was supplied from a serial walk. Without a walk, a path's length and place in the cycle are unknown, so the supplied offsets are an oracle. An honest arm would write each path into a private per-lane arena. A lane's pre-RLE1 output within a block is at most n bytes, so arenas never move and published bodies stay addressable for reuse. Each path records the cut that terminated it, the paths are chained in cycle order afterwards (O(paths), 43,114 per copy at stride 256), and the result is gathered into the output with one copy. That is the same class of extra copy that [deferred placement](../deferred-placement/README.md) measures.
* **Reuse inflates nothing in pre-RLE1 coordinates.** Each row still emits one byte. The 194.6 MB of reuse copies become copies of pre-RLE1 bodies, bounded by n per block.

**Smallest decisive next experiment** (not started): attempt 3's Q4x8 and M4x8 kernels with (a) strips built from L inside the clock, (b) private arenas, successor chaining and the gather copy inside the clock, and (c) the RLE1 and CRC pass inside the clock. Run it against the production decoder's inverse, RLE1 and CRC stages given the same L column, which isolates the stages being replaced; whole-pipeline `bzcat` timings are not comparable. Only an arm that beats that comparator on this VM would justify an i9 attempt.
## Attempt 4 · acquisition charged from L, against the production inverse

Frozen at `d5a3020561` before its timing, kept unchanged on `research/entrant-threads-acq-frozen` after a rebase. The plan declares the exploratory runs that already showed the outcome. Both arms receive only each block's L column, primary and stored CRC, and produce the block's pre-RLE1 text. **A8** builds strips and cuts from L inside its clock, runs eight interleaved lanes into private arenas, chains the paths by terminal cut and gathers. **Cells** is the production one-thread inverse, `mibz2::bwt::Cells::invert` at `c42221f2`, driven by [cells_comparator.rs](cells_comparator.rs). Both pass RLE1 and every block CRC on every repetition. 12 rounds, one process per arm per round, in a seeded order ([driver](run4.py), [raw](run4.txt), [readout](run4-stats.txt)).

| | Median |
| --- | ---: |
| A8 total | 1,843 ms |
| — strips and cuts from L | 1,176 ms |
| — lanes | 551 ms |
| — chain and gather | 114 ms |
| Cells inverse | 554 ms |

| Contrast | Median | 3rd / 10th |
| --- | ---: | --- |
| **A8/Cells** | **3.280** | 3.138 / 3.430 |
| lanes only / Cells | 0.986 | 0.942 / 1.024 |
| (lanes + gather) / Cells | 1.172 | 1.141 / 1.244 |

**Frozen verdict: LOSES.** With acquisition charged, interleaved strip lanes take 3.3 times the production inverse on one thread. Two-thirds of that is this record's naive strip pass, about 5.6 ns per row with a branch per row, and it could be made several times cheaper. But the decision does not depend on it. The lanes alone, with strips free, only **tie** the whole Cells inverse. With the gather that replaces supplied placement they lose by 17%. The memoisation that let E1 beat a naive row walk by 4× buys nothing against a kernel that already hides memory latency over rows. The strip lookup array alone writes four bytes per row, and Cells avoids that traffic.

**Conclusion of the investigation.** Concurrent first discovery is exact on real threads and largely realisable: 89% of the model's speedup with yielding lanes. As an acquisition-charged decoder stage, though, it does not beat the production inverse on one thread here, even granting free strips, and it loses to block parallelism across threads. The theorem's value is its schedule, the lockstep latency-hiding lanes, not the shared-body economy. Any further attempt needs a strip representation that avoids a per-row index. That is a mathematical question about the representation, not an implementation retry. No i9 run is justified.

**Erratum to attempt 1.** The text above says N walks "about 190 M rows". The pin has **209,706,557** rows per copy (the sum of the L lengths in the dump), slightly more than the 209,700,196 output bytes because RLE1 count bytes are rows. This does not change any ratio.
