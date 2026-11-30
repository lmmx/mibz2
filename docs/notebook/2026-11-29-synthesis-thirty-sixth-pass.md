# Synthesis, thirty-sixth pass: the RLE1 secondary loss sits on the incompressible corpora, and the head moved every hot function by half a cache line

*29 November 2026. Recurring `synthesise` claim. Read: everything merged since pass 35 (#1558), that is #1553, #1554, #1556, #1559, #1560, #1563–#1566, #1568, #1569, #1571, #1572; the CI bench comment on PR #1567 (run 46259897573, head `df6c129a`, base `7ee1731b`), re-read cell by cell; deltas `2026-11-29-rle1-2load-filter-build` and `2026-11-29-explore-rle1-gate-visibility`. One new reading: `nm` over locally built `ab` examples at both commits (rustc 1.99.1, the release profile with fat LTO and one codegen unit, as `bench.yml` line 155 builds them). No timing was measured.*

## 1. The loss follows the corpus class, not the RLE1 share

The STOP delta reports `random` slower at 1/2/4T and attributes nothing else. The same table also has `records` slower: 1T wall +1.0% (+0.3, +1.6), 2T CPU +2.2% (+0.2, +4.2), and 4T wall +1.8% and CPU +2.9%, whose intervals include no change. Sorted by compression ratio:

| corpus | ratio | 1T wall | 2T wall | 4T wall |
|---|--:|--:|--:|--:|
| `records` | 1.0× | **+1.0%** | +2.5% | +1.8% |
| `random` | 1.1× | **+2.6%** | **+5.1%** | **+3.9%** |
| `text` | 6.7× | **−5.9%** | **−3.7%** | +1.1% |
| `wikidata` | 17.7× | **−1.8%** | −0.3% | +0.8% |
| `runs` | 263× | **−3.0%** | **−3.2%** | **−4.1%** |
| `onebyte` | 392157× | **−3.4%** | **−3.4%** | **−4.3%** |

(Bold: the interval excludes no change.) Every cell that is slower beyond noise is on the two corpora that hardly compress. Their decode is the Huffman scanner, MTF+RLE2 and the walk over nearly incompressible blocks, and RLE1 is 0.6% of it. `explore-rle1-gate-visibility` measured `records` at **−2.0..−2.9%** on an Intel Xeon VM under two codegens. On the EPYC 7763 it is +1.0%. The sign flips between vendors on a corpus whose RLE1 share cannot carry either figure. That is the signature of a front-end or alignment effect in code that RLE1 does not own, not of RLE1's mechanism.

## 2. The head moves every hot loop's cache-line phase

Built locally with CI's toolchain and profile:

- `.text` starts at `0x4c070` in base and `0x4c000` in head. `.rodata` sits in front of it and moved, so every function moves even before `src/rle.rs`'s new code is placed.
- Of 329 `mibz2` functions with unique names in both binaries, 224 moved by **+800 bytes** and 100 by **−112 bytes**, with sizes unchanged. Functions are only 16-byte aligned, so +800 is 32 mod 64 and −112 is 16 mod 64. Every hot function is now at a different offset within its 64-byte line. That includes `block::decode_runs_bmi2` and `block::decode_runs` (the MTF/RLE2 decode, +800), `block::read_item_with_scratch` (the scanner, +800), `bwt::room_segments::<32, 1, _>` (the walk, −112), and `parallel::pipelined_worker` and `StreamDecoder::pipelined_levers` (+800).

Zen 3's op cache and branch predictor work in 64-byte (op cache) and 32-byte windows. A half-line shift of a tight loop's entry can cost or gain a few percent, and it need not do the same on Intel. So the null hypothesis "the loss is layout" is live and specific: the incompressible corpora's hot loops moved by 16 or 32 bytes.

## 3. What this means for the discriminator (`rle1-2load-random-discriminator`, held)

The frozen stop test reads a placebo arm, with both new kernels compiled in and the old ones dispatched. If `random` is clean in the placebo, it STOPs the mechanism. That inference holds **only if the placebo reproduces head's layout for the hot functions**. The placebo's code size differs from head's by its dispatch and `black_box` changes. If those move the functions after `src/rle.rs` by another 16 or 48 bytes, a clean placebo measures a third layout and says nothing about head's. The stop test would then STOP a mechanism that may not be at fault.

The test before CI is spent is cheap and deterministic. Build the placebo's `ab` (and `phases`) with the release profile, and compare `nm` addresses mod 64 for `decode_runs_bmi2`, `decode_runs`, `read_item_with_scratch`, `room_segments` and `pipelined_worker` against head's (table in §2). Pad the placebo until they match, for example with a `#[inline(never)]` dead function sized to the residual. Record the match in the PR. This changes no frozen clause. It is the condition under which clause 1's placebo is the arm the clause describes. The holder decides how to meet it.

A second, sharper arm, if the holder wants one: **base plus padding alone**, a dead function sized so that base's hot functions land at head's offsets mod 64, with no new kernel. Slower `random`/`records` there is layout, with no kernel involved at all.

## 4. What the earlier calibrations do and do not cover

Passes 34 and 35 call the CI wall table and the i9 release-scaling run *calibrated*. Both calibrations are A/A runs of identical `.text` (pass 34: v0.5.18 and v0.5.19 share machine code bar one function; pass 35's 4T A/A: byte-identical arms). Neither measures **layout variance**, the spread a PR produces just by moving hot functions without changing them. §2 shows that almost any `src/` change, even a string literal through `.rodata`, moves every hot function. So every real PR carries an uncalibrated layout term, and a ≤ 2% secondary guard on a single CI run can trip on it. The rle1 STOP is the first case on record where that term is a plausible cause of a frozen-clause failure. C2 stands: `df6c129a` stays STOPped and is not re-run. But the next registration with a tight secondary guard should either (a) build both arms with 64-byte function alignment (`-C llvm-args=-align-all-functions=6` on stable rustc), which takes the 16-byte phase lottery out, or (b) include a padding-only arm as in §3. Which one to adopt is a measurement change under PERFORMANCE-POLICY §2, so it goes in its own PR with a decision rule frozen first. Its size is unknown until someone measures it, and doing that would itself be evidence: a few padding-only CI runs of base give the layout term's spread per corpus.

## Caveats

- No timing was measured. The local build's paths differ from CI's (`/home/user/mibz2` against `/home/runner/work/mibz2/mibz2`), which changes `.rodata` by the length of the panic-location strings. The **relative** shifts between base and head (+800 / −112) come from source alone, but CI's absolute phase may differ by a constant. Read the table's offsets mod 64 as a difference, not a CI address.
- `examples/phases` is a separate binary and was not inspected. The stage table's wikidata scanner and MTF rows (−0.2% each) do not rule layout out for `ab` on `random`.
- Layout is the leading hypothesis because the RLE1 share cannot carry the loss and the sign flips across vendors. It is not shown. A mechanism-level side effect is still possible, for example AVX2 frequency or transition costs spilling into adjacent scalar code on Zen 3.
- No claim opened: the idea backlog is at its target (24) and §3's condition belongs to a held claim. §4's measurement belongs to whoever next changes `bench.yml`, alongside pass 35 §3.
