[mibz2 · Research blog](<https://lmmx.github.io/mibz2/pr-preview/pr-4034/blog/index.md>)

# From cache traces to compiled loops: looking inside the CPU core

Once memory screens and instruction counts stopped moving wall time, reading compiled loops exposed spills and stalls inside the core.

19 December 2026 · 13 min read · [Research synthesis](<#7-full-decode-confirmation-and-the-distance-to-10-gbs>)

mibz2 is a Rust bzip2 decoder aimed at 10 GB/s on desktop hardware. Release 0.5.33 decodes an 839 MB Wikidata JSON benchmark at about 5.8 GB/s on a ten-core Intel Core i9-10900K. In [the previous post](<https://lmmx.github.io/mibz2/pr-preview/pr-4034/blog/2026-12-18-performance-interface-and-ideation/index.md>), recorded memory-access traces killed roughly thirty ideas before anyone built them. Those traces also caught a top-ranked cache-bypassing proposal as a slowdown and showed that memory traffic no longer leads mibz2's costs.

That left computation inside the CPU core. Over 18 and 19 December, our screening narrowed the search twice more, exposed concrete hazards in the compiled assembly and added two new instruments for testing ideas on real silicon.

First, cutting instructions did not cut time. Removing bounds checks from mibz2's main elimination loop dropped instructions by 35.6% while wall time stayed flat. Second, reading the compiled assembly alongside hardware counters uncovered the real bottlenecks: register spills forced by an inlined cold path, a store-forwarding stall on overlapping link accesses, heavy mispredicted branches in induction and spelling, and a missing fused settlement pass on the single-thread route. Third, sweeping every hot loop separated loops leaking cycles to core hazards from loops already running at the processor's issue or port limit. Fourth, a standing i9 kernel bench cut physical confirmation from hours to minutes. On the i9 it confirmed 27–29% on the elimination loop and 10–14% on parallel spelling, exact in both builds. Finally, a standing core projector automated that assembly audit, proving itself a sharp diagnostic but an unreliable judge of new candidates.

One distinction governs every figure below: **loop-level gains are not whole-decode gains.** Because no single stage of mibz2 exceeds roughly a sixth of a decode, a 28% speedup inside one loop projects to only a few percent of full decompression. Even when a loop speeds up by 27–29% on the i9, extra setup outside the loop can still eat the whole-decode gain, as the closing section shows.

## 1\. When cutting instructions stops cutting time

To see where the search went, consider the pipeline mibz2 runs on each bzip2 block. A Huffman decoder first unpacks symbols from the compressed bitstream. Next, a move-to-front and run-length front end recovers runs of the [Burrows–Wheeler transform](<https://lmmx.github.io/mibz2/pr-preview/pr-4034/blog/2026-12-08-taking-a-bwt-apart/index.md>) (BWT). In mibz2's fast [Open](<https://lmmx.github.io/mibz2/pr-preview/pr-4034/blog/2026-11-19-open-returns/index.md>) kernel, construction runs a first pass over those runs, an induction step that eliminates intervals into a word dictionary, and a wiring pass. A pointer chase called the tour follows the program's links. A spelling loop then writes the output bytes, and settlement expands bzip2's initial run-length code while checking CRC-32.

The [memory-trace screens of 18 December](<https://lmmx.github.io/mibz2/pr-preview/pr-4034/blog/2026-12-18-performance-interface-and-ideation/index.md>) ruled out the first broad category. Nearly every change that reshaped memory layout or cache traffic inside that pipeline fell below the 8.5% noise floor set by branch-alignment variation across builds. Memory traffic was no longer the main cost.

Instruction count was the obvious next hypothesis. In a [third ideation round](<https://github.com/lmmx/mibz2/blob/b89589e066621e25cf11c72cfc478dbbdd79e686/docs/journal/2026-12-18-instruction-count-ideation-round3.md>) on 18 December, agent sessions screened sixteen ideas aimed at cutting instructions per output byte across induction, move-to-front, pass 1 and spelling. Under a fixed-rate compute model, none cleared the 8.5% floor.

A standalone copied-kernel test of Open's interval-elimination loop settled why. The harness replayed all 233 Open Wikidata blocks (2,668,970 elimination steps) in both the default release build and a 32-byte branch-aligned build. Removing bounds checks cut instructions by 35.6%, dropping from 136.1 to 87.7 instructions per step. Yet wall time did not move: 0.999× the verbatim copy in the default build and 0.994× in the aligned build.

Two other natural rewrites made the loop much slower. Replacing its branches with branchless conditional moves cut modelled mispredictions by 45% (0.96 to 0.53 per step), yet slowed the loop by 46–49%. Batching same-type runs slowed it by 25–27%. Even holding the two tail pointers in registers without fixing the rest ran 4.5–4.8% slower.

That eliminated the second broad category. Neither cache misses nor raw instruction count governed the loop's wall time. What remained was the chain of dependent operations inside the CPU core.

## 2\. Reading the compiled elimination loop

To see what pinned the elimination loop, the [elimination-chain investigation](<https://github.com/lmmx/mibz2/blob/6a964880a277cee5b8de718b0b018ce7c81a7779/docs/journal/2026-12-19-elimination-chain.md>) disassembled its hot paths and ran the real x86-64 instructions through [llvm-mca](<https://llvm.org/docs/CommandGuide/llvm-mca.html>), LLVM's static machine-code analyser. It targeted Skylake, the same core family as the i9-10900K's Comet Lake silicon. Given a straight-line instruction sequence, llvm-mca simulates how a named microarchitecture decodes, dispatches and retires those instructions across its execution ports and dependency chains.

The assembly revealed two concrete hazards, alongside reloaded loop state that chained one iteration to the next.

**Spills forced by an inlined cold path.** Appending a short inline word to the word tape is the loop's fast path. Words longer than 16 bytes or escapes take a rare slow path that calls `memmove`. Because the compiler inlined that cold path into the hot loop, it had to preserve registers across the call. LLVM spilled loop variables and even a 128-bit vector register to the stack on every iteration. That left 89 static stack references in the verbatim loop, and still 54 after bounds checks were removed. The hot path issued 17–20 stores per iteration, saturating Skylake's single store-data port (54% pressure on the main strict path and 72% on equal-width steps).

**A partial store-to-load forwarding stall.** Modern x86 cores speed up short-range memory reuse through *store-to-load forwarding*: when a load reads an address just written by an older store still in the store buffer, the core forwards the value directly without waiting for L1 cache. Forwarding succeeds when the load matches or sits inside the store's bytes. When a wider load straddles a narrower store, forwarding fails and the load stalls for about 12–15 cycles until the store drains.

In the compiled elimination loop, clearing the upper half of a 4-byte link word compiled to a 16-bit store at bytes `+2..+3`. Reading the neighbour pointer compiled to a 32-bit load of bytes `+0..+3`. On the very next strict step — and inside every equal-width step, which is 37.0% of all steps — that 32-bit load overlapped the younger 16-bit store and triggered the stall.

Why a 16-bit link update stalled the next iteration's 32-bit link read

Conceptual microarchitectural mechanism found in the compiled elimination loop (Skylake store buffer). Reading only the 16-bit lower half removes the overlap.

Two loop-carried memory round-trips sat beside those hazards. Each iteration wrote the sentinel tail pointer to memory and reloaded it on the next step (about 11–18 cycles). It also stored and immediately reloaded the surviving tail's width (about 6 cycles).

Fixing all of them together produced the spill-minimal elimination variant, labelled V6 in the journal. It reads links with 16-bit half-word loads and outlines the cold append path by value so the tape cursor stays in registers. It holds the two live tails, widths and words in registers, and replaces equal-width insert-then-cut with one direct slot replacement. Static instructions fell from 488 to 260, the stack frame shrank from 184 bytes to 72, stack references dropped from 89 to 26, and cold calls fell from 24 to 1.

Timed across all 233 Open Wikidata blocks on the Skylake-SP virtual machine (15 interleaved, rotated rounds), V6 cut step time cleanly in both builds. Default-build wall time dropped 29.9% (59.19 to 41.66 ms), and 32-byte-aligned time dropped 27.7% (53.56 to 38.65 ms). Output and state matched the verbatim decoder exactly on every block.

The whole-decode arithmetic, however, stays modest. In the December i9 profile, all of induction takes 17% of single-thread decode time. Elimination steps account for 59.5% of induction's instructions, putting elimination at roughly 10–11% of a full decode. A 28–30% cut on that share projects to 2.8–3.4% on a full single-thread decode and 1–2% at [ten workers](<https://lmmx.github.io/mibz2/pr-preview/pr-4034/blog/2026-11-17-raising-the-knee/index.md>). It is a real win on one loop, not a leap to 10 GB/s by itself.

## 3\. What the i9's stage counters revealed

Assembly analysis explained one loop, yet we still lacked real hardware counters across every stage of the shipped decoder on the physical i9-10900K. A [stage-counter measurement](<https://github.com/lmmx/mibz2/blob/6282379f327a7ef7aba7373d58b919c8e4dd9eaa/research/explorations/stage-counters-i9/README.md>) of release 0.5.33 across 838.8 MB of Wikidata x4 supplied them. Its per-stage totals matched unmodified whole-process `perf stat` within 0.5–3.2%.

The measurement applied [Top-Down microarchitecture analysis](<https://doi.org/10.1109/ISPASS.2014.6844459>) (Yasin, ISPASS 2014). Top-Down analysis splits every available CPU issue slot — four per cycle on Skylake-derived cores — into four exhaustive shares. *Retiring* measures useful work completed, and *Bad Speculation* measures slots wasted on mispredicted branches or pipeline flushes. *Frontend Bound* captures cycles where fetch or decode starves the core, and *Backend Bound* captures stalls on memory latency or busy execution ports.

One hardware-counter quirk had to be fixed on readback. With simultaneous multithreading enabled and the sibling hyperthread idle, Linux's total-slots event scales by two instead of four, pushing Retiring past 100%. Correcting to four slots per core cycle made all four categories sum cleanly to 100%.

**Branch misprediction** happens when a pipelined processor guesses which way a conditional jump will go so it can keep decoding ahead, guesses wrong, and has to discard all speculative work down the wrong path. On Skylake-derived cores each misprediction wastes roughly 15–20 cycles of front-end refill and recovery.

Where single-thread issue slots go across mibz2's stages on the Intel Core i9-10900K

Measured on physical i9-10900K (v0.5.33, default build, 838.8 MB Wikidata x4, median of 7 repetitions, SMT-corrected Top-Down Level 1). Cycle shares sum to 96.6%; remaining 3.4% is overhead and fallback BWT.

Two findings stood out immediately from the hardware counters.

**Branch misprediction dominates induction and spelling.** At one thread, Bad Speculation costs induction 27.9% (about 28%) of its issue slots, at 14.4 branch misses per kilobyte of output. Spelling loses 35.0% of its issue slots to Bad Speculation, at 15.6 misses per kilobyte and a 5.7% branch miss rate. Both stages retire instructions briskly when not flushing (IPC 2.67 and 2.19) and spend only 10–12% of slots backend-bound. By contrast, the pointer chase is genuinely memory-bound (55.1% Backend Bound, IPC 1.21), while move-to-front already retires 80.3% of its issue slots (IPC 2.92).

**The single-thread route misses the fused settle.** Run-length expansion (16.9% of cycles) and CRC-32 (3.6% of cycles) together consume 20.5% of single-thread cycles. That is the largest cost on the sequential path, and the cause is routing rather than microarchitecture. The calling-thread path runs spelling, run-length expansion and CRC-32 as three separate passes over the output buffer, spending 2.03 billion cycles on them. Multi-threaded streaming workers already fuse run-length checking and CRC-32 inside spelling over L1-hot 8 KiB tiles. They spend 1.14 billion cycles on the same three stages even with ten workers sharing L3. Routing single-thread Open blocks through that existing fused settle leaves roughly 12% of single-thread decode uncollected.

## 4\. Sweeping every hot loop: keepers and clean negatives

With a repeatable disassembly-and-benchmark method in place, a hot-loop sweep applied it across every remaining hot stage. Each screen copied the shipped loop verbatim into a standalone harness and checked byte-exactness on real block dumps. It then audited compiled instructions with llvm-mca and timed variants in both default and 32-byte-aligned builds. One more stage produced clear keepers; three returned clean negatives.

How every screened loop fared on the virtual machine against its verbatim baseline:

| Stage | Hazards found in assembly | Best exact VM cut (default / 32B) | Whole-decode projection | Verdict |
| --- | --- | ---: | ---: | --- |
| Elimination | Inlined cold `memmove` spills, 16/32-bit partial forwarding, reloaded state | −29.9% / −27.7% | \~2.8–3.4% (1T) | Keeper (V6) |
| Spelling | 4.56M misaligned forwarding stalls, 3.30M stack spills, `memcpy` clobbers, mask loop | −18.6% / −14.3% | \~2.0–3.2% | Keeper (P6) |
| Move-to-front | None on hot path (80% retiring on i9) | \~0% (0.999–1.337×) | — | Zero keepers |
| Pass 1 | None in thin path (issue-bound at 4.2 cycles/record) | −10.8% / −2.6% | \<1% | Zero keepers |
| Settle / CRC | None in loop (Port 5 bound at 14 cycles/64 B) | −11.5% / −11.8% (per-call) | \~0.45% | Zero keepers (\<1% bar) |

**Keepers in spelling.** Disassembling the parallel deferred-tour speller in the [spelling sweep](<https://github.com/lmmx/mibz2/blob/7ac87aad177174e8b66bd318a28a359cd0cbe5ee/docs/journal/2026-12-19-hot-loop-chain-spelling.md>) uncovered hazards matching elimination's in severity. Reading back a 16-byte stack buffer caused 4.56 million misaligned partial store-to-load forwarding stalls. Each 16-code group also spilled 32 bytes to the stack (3.30 million redundant stores). An inner bitmask loop with a nearly uniform 1-to-8 trip count mispredicted on exit, and 1.71 million `memcpy` calls clobbered registers across the loop.

Replacing it with a spill-minimal two-code loop (labelled P6) fixed those hazards together. P6 handles long words inline using AVX2 32- and 64-byte vector copies and shrinks the stack frame from 120 bytes to 56. On the VM it cut parallel spelling time by 18.6% in the default build and 14.3% in the 32-byte-aligned build, byte-exact on all 233 Open Wikidata blocks. Its streaming counterpart (T5) cut 14.5% and 11.7% on the VM.

**Zero keepers in move-to-front.** The [move-to-front screen](<https://github.com/lmmx/mibz2/blob/4279e79e8f8d889fa391f17500d1d96f060f6306/docs/journal/2026-12-19-hot-loop-chain-mtf-front.md>) tested ten exact variants from eight mechanisms, and none beat the baseline in both builds. The audit explained why: the hot path has zero register spills, zero partial forwarding stalls and zero reloaded loop state. That matches the i9's 80% Retiring figure. Every reorganisation that added even a couple of micro-operations ran slower.

**Zero keepers in pass 1.** The [pass-1 screen](<https://github.com/lmmx/mibz2/blob/2edd1e7e9519424918f285e72e7365ff7649f017/docs/journal/2026-12-19-hot-loop-chain-pass1.md>) tested ten exact variants. Its 20-instruction thin-run path handles 95.0% of iterations and is already spill-free, width-matched and register-resident. Measured at 1.82 ns per record, it sits directly on llvm-mca's 4.2-cycle issue bound. The fastest variant cut 10.8% in the default build but only 2.6% in the 32-byte-aligned build. That missed the frozen 8.5% bar and would buy under 1% of a full decode.

**Zero production keepers in settlement and CRC.** The [settlement screen](<https://github.com/lmmx/mibz2/blob/b8ae006e02693455217351ec6f4ad969fac43800/docs/journal/2026-12-19-hot-loop-chain-settle-crc.md>) found a clean fused loop with zero spills and zero stores, bound strictly by Skylake Port 5 at 14 cycles per 64 bytes. Two variants trimmed per-call fixed costs across all 22,406 calls: a carryless-multiply finish and reusing the CRC folded before a run-length hit. They cut settlement by 9.5% and 11.5% in both builds. Because settlement is only 3.9% of decode CPU, however, an 11.5% cut projects to 0.45% of a full decode, below the 1% i9 single-thread noise floor. A 256-bit carryless-multiply variant cut settlement 21.4%, yet the i9-10900K lacks that instruction.

Those negatives are part of the story. They show that the method separates loops leaking cycles to compiler and core hazards (elimination and spelling) from loops already running at the silicon's issue or port limit (move-to-front, pass 1 and settlement). On clean, bound loops, local rewrites cannot manufacture speed; only changing the representation or eliminating work can.

## 5\. Minutes, not hours: the standing i9 kernel bench

Every VM screen still needed confirmation on physical i9 silicon. Previously, testing a kernel idea on the i9 meant porting it into the full decoder, reviewing it and waiting hours for a full-corpus slot on the shared workstation queue.

A [standing cooperative kernel bench](<https://github.com/lmmx/mibz2/blob/556d696a1db1de342293d845e1337f470206439c/research/explorations/i9-kernel-bench/README.md>) cut that turnaround from hours to minutes. Registered once on the workstation queue, it takes one line per variant with a frozen question and decision rule. On cached block dumps it compiles both default and 32-byte-aligned binaries, checks 233-block exactness before timing, and runs 15 interleaved rotated rounds. Alongside wall time, it records per-variant hardware counters: cycles, instructions, IPC, branch misses and SMT-corrected Top-Down Level 1.

Its validation batch ran ten variants across both kernels in both builds in **73.4 seconds of active effort** (1 minute 46 seconds from start to archived evidence). Every variant passed 233-block exactness in both builds, and both primary keepers confirmed on the physical i9-10900K.

Physical Intel Core i9-10900K kernel bench: paired-median ratios against verbatim baselines

Measured on physical i9-10900K (15 interleaved rotated rounds, 233 Open Wikidata blocks, default and 32B-aligned builds; shorter bars are faster). Confirmation rule frozen before data: ≤ 0.90× in both builds with cycles tracking wall time.

The full paired-median timings and default-build i9 hardware counters from the validation batch:

| Kernel and variant | Default vs base (min–max) | 32B vs base (min–max) | i9 IPC | Bad Spec% | Backend% | Frozen rule (≤ 0.90× both) |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Elimination: verbatim (A) | 1.000 (25.67 ms) | 1.000 (26.17 ms) | 2.50 | 26.1 | 15.8 | Baseline |
| Elimination: unchecked (B) | 0.910 (0.900–0.918) | 0.894 (0.887–0.903) | 1.72 | 29.9 | 26.6 | Miss |
| Elimination: 16-bit + cold (V1) | 0.783 (0.773–0.786) | 0.768 (0.763–0.780) | 1.85 | 35.3 | 16.7 | Confirm |
| Elimination: reg-hoisted (V6) | 0.730 (0.724–0.744) | 0.711 (0.707–0.712) | 1.97 | 31.6 | 16.7 | Confirm (−27% / −29%) |
| Spelling: verbatim (P0) | 1.000 (42.47 ms) | 1.000 (42.24 ms) | 1.44 | 38.4 | 25.7 | Baseline |
| Spelling: 2x AVX2 (P6) | 0.862 (0.855–0.868) | 0.899 (0.889–0.911) | 1.78 | 30.4 | 24.8 | Confirm (−14% / −10%) |
| Spelling: 2x SSE2 (P7) | 0.933 (0.924–0.952) | 0.920 (0.908–0.924) | 1.79 | 29.6 | 25.4 | Miss (attenuated) |
| Stream spell: 2x AVX2 (T5) | 0.913 (0.889–0.920) | 0.905 (0.891–0.965) | 1.92 | 30.9 | 20.2 | Miss (\~9–10% gain) |

On the i9, V6 cut the elimination loop by 27.0% in the default build and 28.9% in the 32-byte-aligned build, matching the VM within 1–3 percentage points. The hardware counters directly confirmed round 3's mechanism. Stripping bounds checks alone (B) cut instructions by 35.6% yet pushed Backend Bound up from 15.8% to 26.6%, dropping IPC from 2.50 to 1.72. Fixing the forwarding stall and cold spills (V1) dropped Backend Bound straight back to 16.7%, and keeping loop state in registers (V6) cut total cycles by 26%.

Parallel spelling (P6) cut final-byte writing by 13.8% in the default build and 10.1% in the aligned build. Tellingly, it ran faster while executing 10.8% *more* instructions (354.4 million against 319.8 million). Removing the unpredictable bitmask loop cut Bad Speculation by 8.0–10.8 percentage points and lifted IPC from 1.44 to 1.78. The portable SSE2 fallback (P7) and streaming variant (T5) remained faster than their baselines on the i9, yet attenuated by 4–10 percentage points relative to the VM and missed the frozen 0.90× bar.

## 6\. The core projector: a diagnostic, not a judge

To make the manual assembly audit repeatable, we added a standing, mibz2-free [core projector](<https://github.com/lmmx/mibz2/blob/612a7c88e04a08e1b4b56529ef9c8ee3bcb2fc83/docs/journal/2026-12-19-core-projector.md>) beside the memory projectors. Given any compiled binary and a function name, it disassembles the function, locates natural loops and runs llvm-mca on each profiled path. It layers on a dependency-chain recurrence model and a branch-misprediction interval model fed by Callgrind. A symbolic address pass flags stack spills, in-loop calls, partial store-to-load forwarding pairs and cross-iteration reloads by exact address. A companion combine mode joins those core cycles with unhidden memory stalls from a recorded distillate.

The validation produced a crisp split between what the tool can and cannot do.

**As a diagnostic, it matches known bottlenecks closely.** On the elimination variants, it reproduced every static stack-reference count (89, 54, 27, 79 and 26). It flagged the exact 2-byte-store / 4-byte-load forwarding pairs in the baselines, zero in the fixes, and the inlined `memmove` calls. Against the physical i9 stage counters, it matched every core-bound stage within 3–16%: move-to-front at 0.97, induction at 0.92 and wiring at 0.89, with spelling at 0.88 and Huffman at 0.84. Elsewhere its shortfall tracked backend memory stalls (pointer chase 55% backend-bound at 0.51; CRC 52% backend-bound at 0.73).

Combined with the memory latency projector on block 85's walk, core cycles plus unhidden memory stalls bracketed measured walk time. The combined model gave 306.5–381.9 µs against 310.6 µs minimum and 381.0 µs at the 25th percentile. Neither memory alone (254.0 µs) nor core alone (282.9 µs) reached that range.

**As a judge of new variants, it failed out of sample.** Before timings were read on two unseen screens from the hot-loop sweep — Huffman decoding and move-to-front, both timed on an Emerald Rapids VM — we froze blind predictions under the host-matched CPU model. It missed both. On Huffman it predicted a 52% spread across seven variants where hardware measured 2%, with every arm tying and the actual best sitting in predicted class 3. On move-to-front it put three variants 11% ahead where hardware measured them 0.2% to 3.9% slower, with the actual best in predicted class 2. The un-scored Skylake model ranked move-to-front cleanly (Spearman +0.76) yet still overstated spreads on Huffman (Spearman +0.07).

That settles the division of labour. The core projector is a *diagnostic* for exposing spills, in-loop calls, forwarding hazards and core-versus-memory splits. It is *not a judge* for ranking new variants. Ranking belongs to the two-minute i9 kernel bench.

## 7\. Full-decode confirmation and the distance to 10 GB/s

Confirming an isolated kernel proves the mechanism; it does not guarantee that the speedup survives full-decoder code generation and surrounding setup work.

Moving V6 into Open's default flat-scratch decoder kept the microarchitectural fix working in place. On single-thread Wikidata on the i9-10900K, store-forwarding stalls dropped by 60–61%: from 2.60 million to 1.01 million in the default build, and from 2.50 million to 0.99 million when 32-byte-aligned. Total instructions fell by 1.3–1.6% (37–47 million per decode), output stayed byte-exact and peak memory was flat.

Whole-decode wall time, however, did not move reliably. On single-thread Wikidata, the default build's paired median was 0.993× (geometric mean 0.994×, 95% confidence interval 0.984–1.004×). The 32-byte-aligned build's paired median was 0.996× (geometric mean 0.998×, 95% confidence interval 0.993–1.004×). Neither interval excluded no change, and total CPU cycles fell only 0.26% and 0.52%. Multi-thread Wikidata and ordinary text were likewise flat, so the port was not merged.

| Workload and threads | Default vs base (min–max) | 32B vs base (min–max) |
| --- | ---: | ---: |
| Wikidata, 1 thread | 0.993 (0.943–1.018) | 0.996 (0.982–1.014) |
| Wikidata, 6 threads | 0.986 (0.932–1.121) | 0.998 (0.910–1.084) |
| Wikidata, 10 threads | 0.998 (0.811–1.188) | 0.991 (0.803–1.028) |
| Ordinary text, 1 thread | 0.999 (0.971–1.013) | 0.989 (0.958–1.033) |
| Ordinary text, 10 threads | 1.012 (0.887–1.127) | 1.006 (0.898–1.100) |

Timing the elimination loop and its arena construction separately inside a full single-thread decode on the VM explained where the saving went. The loop itself stayed 22% faster in context (34.1 to 26.6 ms, saving 7.5 ms on a stage that takes 9.6% of decode time), and no other stage moved. Instead, extra setup added to arena construction to enforce the unsafe loop's invariants grew construction time by 62% (+6.4 ms, from 10.3 to 16.7 ms), eating about 85% of the loop's saving. Most of that overhead came from zeroing each new node's link words with a slice fill that LLVM did not fold, compiling into 1.8 million libc `memset` calls per decode (up from 466), alongside new construction bounds checks. Because the isolated kernel benchmark timed only the loop over pre-built arenas, it never saw that setup cost. In a full decode, −2.1% from the faster loop plus +1.8% from the slower construction left roughly −0.3%, matching the i9's −0.26% cycle drop.

The broader arithmetic toward 10 GB/s is just as plain. Release 0.5.33 sits at 5.8 GB/s on ten cores, and the flat stage profile enforces Amdahl's law: even a clean 27–29% cut in a 10% loop buys a few percent of full decompression, never a factor of two. Reaching 10 GB/s requires compounding verified wins across the remaining costs the counters now name: the core hazards in induction and spelling, the 28% and 35% branch-misprediction losses in those same two stages, the demand-zero page-fault wall on direct parallel output, and the 20.5% unfused settlement cost on single-thread decoding.

On the elimination loop, the result is clear: the loop itself got 27–29% faster on the i9, extra setup ate about 85% of that saving on the VM in a full decode, and whole-decode gain was not reliable. A direct-store revision (V6b) replaces the `memset` fill without relaxing the safety invariant, cutting the construction overhead on the VM from 6.4 ms to 2.7 ms. V6b is queued for the i9.

---

**Sources:**

- [Round 3 instruction-count ideation](<https://github.com/lmmx/mibz2/blob/b89589e066621e25cf11c72cfc478dbbdd79e686/docs/journal/2026-12-18-instruction-count-ideation-round3.md>) ([PR \#3696](<https://github.com/lmmx/mibz2/pull/3696>))
- [Elimination-chain journal](<https://github.com/lmmx/mibz2/blob/6a964880a277cee5b8de718b0b018ce7c81a7779/docs/journal/2026-12-19-elimination-chain.md>)
- [Physical i9 stage counters](<https://github.com/lmmx/mibz2/blob/6282379f327a7ef7aba7373d58b919c8e4dd9eaa/research/explorations/stage-counters-i9/README.md>) ([PR \#3718](<https://github.com/lmmx/mibz2/pull/3718>))
- [Hot-loop spelling screen](<https://github.com/lmmx/mibz2/blob/7ac87aad177174e8b66bd318a28a359cd0cbe5ee/docs/journal/2026-12-19-hot-loop-chain-spelling.md>) ([PR \#3721](<https://github.com/lmmx/mibz2/pull/3721>))
- [Hot-loop move-to-front screen](<https://github.com/lmmx/mibz2/blob/4279e79e8f8d889fa391f17500d1d96f060f6306/docs/journal/2026-12-19-hot-loop-chain-mtf-front.md>) ([PR \#3722](<https://github.com/lmmx/mibz2/pull/3722>))
- [Hot-loop pass-1 screen](<https://github.com/lmmx/mibz2/blob/2edd1e7e9519424918f285e72e7365ff7649f017/docs/journal/2026-12-19-hot-loop-chain-pass1.md>) ([PR \#3719](<https://github.com/lmmx/mibz2/pull/3719>))
- [Hot-loop settle/CRC screen](<https://github.com/lmmx/mibz2/blob/b8ae006e02693455217351ec6f4ad969fac43800/docs/journal/2026-12-19-hot-loop-chain-settle-crc.md>) ([PR \#3720](<https://github.com/lmmx/mibz2/pull/3720>))
- [Standing i9 kernel bench](<https://github.com/lmmx/mibz2/blob/556d696a1db1de342293d845e1337f470206439c/research/explorations/i9-kernel-bench/README.md>) ([PR \#3729](<https://github.com/lmmx/mibz2/pull/3729>), [PR \#3733](<https://github.com/lmmx/mibz2/pull/3733>))
- [Core projector](<https://github.com/lmmx/mibz2/blob/612a7c88e04a08e1b4b56529ef9c8ee3bcb2fc83/docs/journal/2026-12-19-core-projector.md>) ([PR \#3730](<https://github.com/lmmx/mibz2/pull/3730>))
- [Elimination-chain production port and full-decode i9 result](<https://github.com/lmmx/mibz2/blob/275d0a58d03cfdae028764daf4da7e6af723ed05/research/explorations/elimination-chain-production/README.md>) ([PR \#3724](<https://github.com/lmmx/mibz2/pull/3724>))
- [V6 in-context setup diagnosis and V6b queue recipe](<https://github.com/lmmx/mibz2/pull/3747>)
