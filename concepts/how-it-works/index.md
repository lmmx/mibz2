# How it works

*Updated for v0.5.33 and the [stage-by-stage cost map](<https://lmmx.github.io/mibz2/stages/index.md>) (previously synced at v0.5.18).*

mibz2 decodes bzip2 streams byte for byte as libbzip2 1.0.8 defines them, checking every block CRC and stream CRC while running blocks in parallel across CPU cores and exploiting memory-level parallelism within each block. For the full mathematical, hardware-counter, and proof-anchored breakdown of each phase, start at [Decoder stages](<https://lmmx.github.io/mibz2/stages/index.md>).

## The eight-stage Open pipeline

On compressible blocks—such as structured text and JSON dumps, which make up the primary Wikidata workload—mibz2 runs [Open](<https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/index.md>) (`bwt::OpenCells`), avoiding a full per-row T-vector altogether. Each block passes through eight stages:

1. **[Huffman decoding](<https://lmmx.github.io/mibz2/stages/huffman/index.md>)** unpacks canonical Huffman codes from the bit stream via a 10-bit \\(K \\le 3\\) root table and hands downstream workers a compact one-byte-per-symbol buffer (`SymBuf`) with a sparse escape list for symbol `256` (shipped in v0.5.29).
2. **[MTF and runs](<https://lmmx.github.io/mibz2/stages/mtf-and-runs/index.md>)** undoes move-to-front (keeping the top 32 symbols in two vector registers) and bijective base-2 RLE2, emitting compact two-byte `(byte, run_len)` records directly without materialising the 900 KiB column \\(L\\).
3. **[Pass 1](<https://lmmx.github.io/mibz2/stages/pass-1/index.md>)** sweeps those run records once: short ("thin") runs of width \\(\\le 16\\) are stored sixteen-at-a-stroke via AVX2 into per-byte `OutQ16` rank queues carved out of the block's own output buffer, while long ("thick") runs become strips for induction.
4. **[Induction and elimination](<https://lmmx.github.io/mibz2/stages/induction/index.md>)** builds an open-complement discrete interval exchange and repeatedly eliminates thick strips from the right end (`WordIET.step`), replacing the full \\(n\\)-row permutation by its first-return map onto the \\(m\\) retained thin rows while collecting skipped bytes into return words on a flat tape.
5. **[Wiring](<https://lmmx.github.io/mibz2/stages/wiring/index.md>)** pairs the sealed bands from induction with Pass 1's per-byte rank queues to write out the navigable `4 B × m` links array (forward or bidirectional XOR edges).
6. **[The tour's chase](<https://lmmx.github.io/mibz2/stages/chase/index.md>)** plants anchor flags in the links array and runs eight interleaved pointer-chasing lanes in lockstep (`run_out_u16_v2_fast`), hiding L2/L3 cache latency while recording the cycle's 16-bit word codes into tour pages.
7. **[Spelling](<https://lmmx.github.io/mibz2/stages/spelling/index.md>)** walks the chased tour pages linearly, expanding literals, inline words (\\(\\le 16\\) B), and `LONG` flat-tape slices into the decoded pre-RLE1 bytes (evacuating remaining tour pages into `edges` when in-place output catches up).
8. **[Settle](<https://lmmx.github.io/mibz2/stages/settle/index.md>)** expands any four-byte RLE1 quartets and verifies the MSB-first IEEE CRC-32. On ten-thread streaming workers (`StreamDecoder`), settlement is fused into 8 KiB L1-hot chunks during spelling (`PageSettlement::settle`), cutting the combined cycle cost of spelling, RLE1, and CRC by 44% compared with the separate passes still used by single-thread `mibz2::decode`.

## Threads

How those eight stages are scheduled across cores depends on the entry point and thread count:

- **Single-threaded (`decode`, `BzReader::new`, `decode_blocks`).** All eight stages run sequentially on the calling thread through `decode_block_compact`. Open runs `try_run` → `try_walk_direct` (`spell_direct_no_settle`), followed by separate `rle::unrle` and `crc::crc32` passes (`finish`).
- **Streaming parallel (`StreamDecoder`, `BzReader::parallel`).** One dedicated **scanner** thread decodes each block's header and compact Huffman stream in order—finding block boundaries exactly without searching for block magic, so an accidental magic inside payload data is never mistaken for a block—and hands `SymBuf` items to a pool of independent **workers** (eight workers plus one scanner on a ten-core i9-10900K, chosen by `Plan::for_threads` from live topology and L3 cache size). Each worker runs stages 2 through 8 with fused L1-hot `spell_settle`, and the **reader** consumes finished blocks in order, surfacing any block error only once every earlier block has been read. Memory stays bounded by `SLOTS_PER_THREAD = 4` in-flight slots, recycled output pools, and a `READY_BYTES` (12 MiB) unread cap.
- **Direct whole-output parallel (`decode_parallel` on high thread counts, v0.5.31–v0.5.33).** When decoding an entire in-memory `.bz2` slice with ten or more unpinned threads on desktop hardware (outputs up to 1 GiB before v0.5.36, which decodes larger ones once too), `placed::contiguous::budget::attempt_budget` locates candidate 48-bit block magics in parallel (`magic_scan`), letting every worker decode Huffman streams concurrently. For admissible Open blocks, workers run the **deferred interval tour** (`Program::record` → `interval_rle::edited_length` → `Program::emit`, v0.5.33) to learn each block's exact post-RLE1 length early and spell directly into the caller's contiguous output slice with CRC folded in 32 KiB tiles. Any speculative mismatch or refusal falls back seamlessly to the verified streaming path.

## Fallback BWT walks

Not every bzip2 block benefits from Open's thick-strip elimination. mibz2 routes every block behind `bwt::InverseBwt`, preserving exact parity on arbitrary and multi-cycle inputs:

- **`bwt::Cells` and `bwt::LazyCells`** handle moderately compressible blocks (such as ordinary source code and prose) that fall outside Open's admission cap, running Rauzy–Veech induction over run records directly (switching to lazy letter slots at higher worker counts to reduce cache pressure).
- **`bwt::Segmented`** handles dense binary and random blocks that no run-compressed route admits. It builds a full T-vector and walks it with 32 interleaved chains ([Why 32 couriers beat one](<https://lmmx.github.io/mibz2/concepts/couriers/index.md>)): 512 pseudo-random rows (including the block's start) are flagged as segment starts, 32 lanes walk segments in lockstep with software prefetching in branchless `room`-length passes (after libsais's chain decode, [\#37](<https://github.com/lmmx/mibz2/pull/37>)), and segments are joined in order. Blocks under 64 KiB use a plain walk.

## Proofs and the cost map

Open's core inversion algorithm is backed by two separate machine-checked [Lean 4](<https://lean-lang.org/>) developments ([Proving what unsafe Rust takes on trust](<https://lmmx.github.io/mibz2/blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust/index.md>)) and an empirical cost model ([Costs defined by the proof](<https://lmmx.github.io/mibz2/blog/2026-12-19-costs-defined-by-the-proof/index.md>)):

- **Mathematical correctness &amp; abstract costs (`research/lean-bwt/`):** Six zero-`sorry` modules over [Mathlib](<https://github.com/leanprover-community/mathlib4>) prove that `WordIET.ofColumn` equals \\(\\mathrm{LF}\_L\\), that right-end `WordIET.step` preserves the discrete [Poincaré](<https://en.wikipedia.org/wiki/Poincaré_recurrence_theorem>) first-return map and return words across all four cases, that `tourReadout` recovers every non-empty block (including periodic and malformed columns), and that exact conservation laws link steps, removed rows, interval drops, tour length, and spelled bytes.
- **Unsafe loop memory safety (Anneal, [Section 9](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-anneal-trial.md#9-full-eliminate_narrow-loop-proof-plans-ac-and-wordiet-bridge-statement>)):** On research branch `research/anneal-elimination-chain-v6` (`ad6bd04c0`), all 18/18 callable bodies of the extracted Narrow elimination kernel—including `put_cold_raw`, `join_word`, all four branch helpers, and the full `eliminate_narrow_raw` loop—are verified against Rust MIR across 16,327 zero-`sorry` Lean lines (proving `step_out_of_range()` unreachable; untainted `con-ron` replay; covers shipped code only if V6/V6b merges).
- **Hardware cost map &amp; planner (`research/cost-map/`, [PR \#3759](<https://github.com/lmmx/mibz2/pull/3759>)):** Joining those Lean-defined counts block by block against Intel Core i9-10900K counters splits algorithmic work from machine price per unit across every stage, prices microarchitectural headroom (`i9-floors.json`), and validates candidate interventions before implementation—see [Decoder stages](<https://lmmx.github.io/mibz2/stages/index.md>) for the live tables and [Lean API docs](<https://lmmx.github.io/mibz2/lean/LeanBwt.html>) for the formal definitions.

## SIMD kernels and portability

`Kernels::detect()` selects SIMD implementations at run time with portable scalar twins on every architecture (`Kernels::scalar()`), and `Kernels::restrict` safely disables individual instruction sets for testing:

- **x86-64:** BMI2 (`shlx`/`shrx`/`bzhi`) for Huffman decoding and MTF bitmask walks; AVX2 for MTF run-record generation (`front_avx2_u8`), Pass 1 sixteen-at-a-stroke queue stores (`process_chunk_slot8_avx2`), 2-load RLE1 expansion (`unrle_avx2_2load`), and fused clean-RLE1+CRC scanning; PCLMULQDQ (SSE4.1/SSSE3) for four-lane CRC-32 folding.
- **aarch64:** NEON twins for MTF and RLE1, and PMULL for hardware CRC-32 folding.
- **Portable core:** Induction, wiring, the tour's chase, spelling, and the 32-chain segmented walk are portable Rust (with optional AVX2 fast paths under investigation for `LONG` copies), so their algorithmic gains hold across both x86-64 and aarch64.
