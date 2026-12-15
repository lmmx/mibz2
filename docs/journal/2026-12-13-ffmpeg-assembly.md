# FFmpeg assembly optimisation: implications for mibz2

13 December 2026 — response to the owner's question about Dmitriy Kovalenko's (@0xfflock) thread on Astra 6.3 and FFmpeg assembly, recorded verbatim at the owner's request. The prose is preserved; the interactive figures are transcribed into static Markdown, and chat citations are replaced with durable links or source notes. The thread was supplied as a transcript of a screen recording; the specific overnight patches were not located. This is an assessment and recommendation, not a new decoder result or authorisation to launch a swarm or resume research.

---

Yes. I think there is something genuinely useful here for mibz2, although not necessarily in the form of directly transplanting FFmpeg's assembly.

What strikes me about the thread is that several of the improvements concern **eliminating unnecessary physical operations without changing the underlying algorithm**. That is particularly relevant to our recent distinction between mathematical work and physical work.

The examples fall into three categories:

- Removing repeated loads, arithmetic and data movement.
- Changing the scheduling, packing and granularity of instructions.
- Exploiting known structure to avoid executing a general-purpose operation.

The third category is particularly interesting in light of Persistent I's constructive acquisition research. The first two might offer more immediate engineering gains.

I've found relevant upstream FFmpeg implementations, but not yet a public patch series containing Kovalenko's specific overnight changes. The transcript also notes that the assembly in the videos was too small to reconstruct reliably. We should therefore distinguish the actual existing code, the improvements described by the author, and our own proposed applications. [^transcript]

## 1. What I could establish from the FFmpeg source

I accessed the upstream assembly and C implementations through GitHub. Several of them exhibit exactly the characteristics described in the thread.

| Optimisation in the thread | Relevant existing FFmpeg code | Potential for mibz2 |
|---|---|---|
| Reuse loaded RGB data | [`rgb2rgb_neon.S`](https://github.com/FFmpeg/FFmpeg/blob/master/libswscale/aarch64/rgb2rgb_neon.S) | High |
| Absorb arithmetic into constants | [`yuv2rgb_neon.S`](https://github.com/FFmpeg/FFmpeg/blob/master/libswscale/aarch64/yuv2rgb_neon.S) | High |
| Wider deinterleaving and stores | `ff_deinterleave_bytes_neon` | Moderate |
| Specialise exact scaling ratios | [`hscale.S`](https://github.com/FFmpeg/FFmpeg/blob/master/libswscale/aarch64/hscale.S) | High conceptual relevance |
| Improve compiler-generated shifts | [`swscale_unscaled.c`](https://github.com/FFmpeg/FFmpeg/blob/master/libswscale/swscale_unscaled.c) | High |
| Restructure Paeth prediction | [`pngdsp.c`](https://github.com/FFmpeg/FFmpeg/blob/master/libavcodec/pngdsp.c) | High, with qualifications |
| Pack AC-3 exponents more economically | [`ac3dsp_neon.S`](https://github.com/FFmpeg/FFmpeg/blob/master/libavcodec/aarch64/ac3dsp_neon.S) | High |

There is also a separate, earlier, publicly merged optimisation by Kovalenko himself, [fframes #178](https://github.com/dmtrKovalenko/fframes/pull/178), from 4 October. It combines widening with multiplication and offset arithmetic with narrowing. This is a particularly good example of the sort of instruction-level algebra we could apply to mibz2.

## 2. AC-3: change the unit of computation

This is probably the clearest example I could verify against actual upstream code.

FFmpeg's `ff_ac3_extract_exponents_neon` currently performs absolute value, leading-zero counting, subtraction and two narrowing operations. It then stores just four result bytes before looping.

**Existing exponent extraction**

```text
[ 32 bit ][ 32 bit ][ 32 bit ][ 32 bit ]
                    |
                   XTN
                    v
[16][16][16][16]     4 × 16 bits
         |
        XTN
         v
[8][8][8][8]         4 × 8 bits

Store 4 bytes, repeat
```

**Potential batched alternative**

```text
[ 32 bit ][ 32 bit ][ 32 bit ][ 32 bit ]
[ 32 bit ][ 32 bit ][ 32 bit ][ 32 bit ]
[ 32 bit ][ 32 bit ][ 32 bit ][ 32 bit ]
[ 32 bit ][ 32 bit ][ 32 bit ][ 32 bit ]
                    |
                    v
[8][8][8][8][8][8][8][8][8][8][8][8][8][8][8][8]
```

*Process multiple independent vectors and pack their useful bytes into a full-width store. Illustrative reconstruction, not the unpublished Astra patch.*

The operation itself hasn't changed. What changes is the number of results being carried through the narrowing and delivery mechanism together.

This has obvious analogues in mibz2:

- Packing symbol and run records.
- Constructing packed edge and spelling descriptors.
- Extracting multiple bitmaps from Huffman or MTF symbols.
- Combining narrow results before writing them to worker scratch.

I would particularly consider this in [`runs::front_avx2`](https://github.com/lmmx/mibz2/blob/master/src/runs.rs), where the instruction budget and register allocation of the front end are already known to be extremely consequential.

## 3. Repeated loads: we have already demonstrated this opportunity

In fact, mibz2 has its own rather good example of precisely the phenomenon described in the first FFmpeg optimisation.

[PR #1703](https://github.com/lmmx/mibz2/pull/1703) replaced the four-load AVX2 RLE1 kernel with a two-load implementation, eliminating hot-loop `memcpy`, `memset` and `vzeroupper` calls.

It achieved a 5.9% improvement on single-threaded text decoding and improvements on run-heavy corpora.

The reason I find the FFmpeg thread interesting is that it suggests systematically looking for similar opportunities across the **newer** implementations, rather than limiting our attention to the established SIMD kernels.

In particular, the Flat/Tour compositions substantially change which values are produced, retained and consumed. Their machine-code economics may differ significantly from the original Open kernel.

A fresh audit could reveal unnecessary physical reloads that were not present, or not removable, in the previous architecture.

## 4. Branch prediction: an important qualification

Kovalenko reports that restructuring the Paeth predictor improves performance by 15–35% despite apparently introducing additional work.

I've read FFmpeg's scalar Paeth implementation. It chooses between three candidates according to comparisons between three absolute differences. Its NEON implementation instead uses vector comparisons and bitwise selection.

This is especially interesting because mibz2's researchers have already discovered something subtler than simply eliminating branches.

The [9 December Cells step-outcome investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-09-cells-step-outcome-lookahead.md) found that eliminating one branch could cause almost all of its mispredictions to reappear elsewhere.

**Branch entropy displacement in LazyCells**

*Existing mibz2 experiment*

| | |
|---|---:|
| Mispredictions removed from TAG test | 404,787 |
| Mispredictions reappearing at ENTRY test | 382,753 (94.6%) |
| Extra instructions | +12.7% |
| Elapsed time | +9.0% |

Consequently, I wouldn't commission another general branchless Cells investigation. That particular avenue has been thoroughly examined.

The more interesting question raised by the Paeth example is whether the **same decisions can be expressed in a different order or dependency structure**, improving predictability without simply displacing the original uncertainty.

That is a materially different research proposition.

## 5. The most immediately exploitable opportunity: Apple Silicon

This thread prompted me to revisit something important in our own repository.

**mibz2 already has an unadopted AArch64 SIMD implementation.**

The existing [NEON + PMULL claim](https://github.com/lmmx/mibz2/blob/master/frontier/claims/aarch64-neon-pmull-kernels.toml) remains at `idea`. Its prototype is preserved on [`build/aarch64-neon-pmull`](https://github.com/lmmx/mibz2/tree/build/aarch64-neon-pmull).

It implements:

| Kernel | Proposed ARM acceleration |
|---|---|
| CRC | Four-lane PMULL folding |
| MTF | Register-resident 32-byte table shuffles |
| Runs front end | NEON bitmap packing |
| RLE1 | Vectorised run detection and expansion |

It has already passed extensive emulated correctness tests, including full corpus parity. However, native performance verification and independent safety review remain outstanding.

Current master still dispatches the relevant accelerated kernels on x86-64, while the ARM paths are scalar.

This could be a considerable opportunity for mibz2 on Macs and ARM servers. Many of the techniques in the FFmpeg thread concern exactly this architecture.

It is separate from the 10 GB/s objective on your Intel workstation, but potentially valuable for the library more broadly.

## 6. Could we conduct the equivalent of Astra's FFmpeg audit?

I think so, and I would be quite interested in the outcome.

However, mibz2 is not starting from a naive implementation. Its existing research has already identified:

- Register spills introducing store-to-load dependencies into the MTF chain.
- Redundant vector constant reloads.
- Execution-port contention from excessive shuffling.
- Compiler-generated rolled loops where straight-line code was expected.
- Cases where writing more bytes is faster than conditionally writing fewer.

See the exceptionally detailed [MTF and OutQ dissection](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-27-explore/mtf-fold-and-outq-dissection.md).

A useful new investigation would therefore not simply ask an agent to optimise every function. It would inspect the current compiled decoder, identify residual unnecessary operations, compare them with the extensive existing research record, and look for opportunities created by the newer algorithms.

The distinction is important:

| | |
|---|---|
| Our current mathematical programme | **Discover a cheaper computational operation.** |
| Our current physical-transfer campaign | **Establish whether that operation produces a paid decoder improvement.** |
| Potential FFmpeg-inspired investigation | **Eliminate unnecessary machine instructions in the realisation of that operation.** |

These are complementary levels of optimisation.

There is even a useful methodological reference in FFmpeg itself: [checkasm](https://ffmpeg.org/doxygen/trunk/md_tests_checkasm_ext_README.html), which combines assembly correctness verification with targeted performance benchmarking. It would be worth comparing its testing techniques with our existing kernel verification machinery, rather than inventing another system.

## My recommendation

I would preserve this thread as a journal entry, with the source-code links and the distinction between verified upstream implementations and the as-yet-unavailable patches.

Once the current physical-transfer campaign has concluded, I would consider a bounded preference swarm favouring **machine-code dissection and instruction elimination in the strongest fully paid decoder implementations**.

Claude Code and Antigravity would both be suitable under our existing harness profiles. There would be no need to interrupt the persistent mathematical researchers or the current swarm.

The reported FFmpeg speedups shouldn't be treated as forecasts for mibz2. Video conversion has much more regular data access than inverse BWT, and several of the reported optimisations are ARM-specific.

Nevertheless, I think the thread is a valuable reminder that even extremely sophisticated algorithms, implemented by experienced performance engineers, can conceal surprisingly expensive and entirely unnecessary machine-level work.

[^transcript]: Owner-supplied `ffmpeg_thread_transcript(1).md`, lines 54–118; transcribed from the 13 December 2026 X thread's screen recording. The recording skips the separately numbered 5/8 post. The actual assembly in the media previews was not reliably legible.
