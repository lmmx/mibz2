# Information-retention audit: where a shortcut's three facts first exist

- Investigation: `decoder-composition--information-retention-audit` (mechanism `handoff-information-retention`)
- Base: `origin/master` `c1404883`; frozen protocol [`PROTOCOL.md`](PROTOCOL.md) at `50078328`, before any data.
- Probe: [`probe/`](probe/) (`#![forbid(unsafe_code)]`, depends on `mibz2` with the existing `moonshot`
  feature, no root edit). Raw rows: [`data/blocks.tsv`](data/blocks.tsv). Findings: [`findings.tsv`](findings.tsv).
- Corpus: all 123 blocks of Wikidata windows `w00`, `w05`, `w11` (`bench-data` `a0692452`), extracted by
  `examples/windows.rs`; blocks files SHA-256 `010e1c5f…`, `f912688a…`, `429a4fab…`; 57,601,754 decoded
  (pre-RLE1) bytes. No timing.

## The question

Essence's third question (`docs/journal/2026-11-24-algorithm-level/essence.md`): which later operation is
needed only because an earlier stage failed to retain, or cannot cheaply exploit, information it already
encountered? Applied to an Open block's handoffs, for the three things a shortcut needs: its **spelling**,
its **boundary rows** and its **final output position**. The companion 2x2
(`decoder-composition--oracle-crossing-2x2`) asks which supplied quantity buys time: (a) each segment's code
IDs in traversal order, (b) each segment's exact pre-RLE1 destination span. This audit asks whether any
station could plausibly supply them.

## The answer in one table

| Fact | Earliest station | Form there | Discarded and recomputed? |
|---|---|---|---|
| **Boundary rows**, L coordinates (maximal L-runs, hence the retained/thick partition and the marked row) | **Huffman symbols** (`block::Symbols`, `src/block.rs:28`), before MTF | Implicit: a non-run symbol opens a run of one row; the RUNA/RUNB group after it is its extension (`src/runs.rs:378`, `:399–408`) | Partly. `runs::front` has each maximal run whole, then cuts it at 127 rows (`src/runs.rs:343`, `:353`); Open re-merges by comparing bytes (`open::maximal`, `src/open.rs:120`) and re-classifies (`split`, `:141`). Cheap: one pass over records |
| **Boundary rows**, F coordinates (where a thick strip lands, a retained row's rank) | **MTF/RLE2 → run records** (`runs::front`) | `(byte, width)` records and per-byte counts | No. The first pass writes `x, thin[a]+thick_rows[a], width|byte` per strip (`src/open.rs:240`); needs byte identity, so not before MTF |
| **Spelling** (a word's bytes from a retained row to the next) | **Open construction** (`Kernel::trace`, `src/open.rs:295`, `:311`, `:324`) | `spelling` + `offsets`/`inline16`/`lens` dictionary | No. Retained to the emitter, which copies it. Only a word's first byte is known earlier (its F bucket, from counts) |
| **Traversal order of codes** — the 2x2's (a) | **The emitter's walk** (`edges[j]` chase, `src/open/lanes.rs`) | Each lane's sequence of codes, consumed immediately | Not retained in shipped code (consumed as spelled). Nothing upstream visits retained rows in cycle order: construction stores each row's successor, a local fact (`edges[dest] = code << bits | next`, `src/open.rs:643–647`) |
| **Final output position, pre-RLE1** — the 2x2's (b) | **The emitter, after all 16 segments finish** (`ends[seg]` at `src/open/lanes.rs:231`; cycle of segments `:411–433`) | Segment order plus per-segment chunk/tail lengths | **Yes, in effect: placed twice.** The stitch places pre-RLE1 bytes (chunk permutation `:457–480`, backward shift `:493–517`); `rle::unrle_in_place` (`src/rle.rs:247`, `src/lib.rs:582`) then places them again post-RLE1 |
| **Final output position, post-RLE1** | **RLE1** | A sequential prefix over pre-RLE1 order | No; it is created here |

## What the real blocks show

**C1, boundary rows before MTF: exact on 123/123 blocks.** Maximal L-run widths computed from the symbol
stream alone, with no MTF list, equal `open::maximal` over `runs::front_scalar`'s records on every block. A
non-zero MTF index always changes the byte, so a maximal run is exactly one non-run symbol and the run group
after it. The retained set in L coordinates (width ≤ 16, plus the marked row) is therefore fixed at the
scanner's handoff. Its value as a lever is small, for a stated reason: every consumer of it (the queues, the
strip destinations) also needs the byte, which MTF supplies at one list operation per maximal run, and the
records route already does exactly that once (`runs::front`; `runs::fold` under `mtf-fold` feeds Open's first
pass straight from the front). Medians: retained rows 14.7% of n (6,532,107 of 57,601,754; 8.82 bytes per
retained row), maximal runs 6.4% of n, symbols 11.0% of n.

**C3, the lanes' anchor positions: no cheap estimate.** With the shipped rule (16 anchors spaced by retained
rank from the marked row), segment spans are far from even: coefficient of variation median 0.74 (max 1.51),
max/min span median 21×, and the even split `n/16` misses the worst segment by a median 184% (max 700%).
Rank in L order carries nothing about cycle position, so an estimate-then-fix-up placement of (b) fails.
Priced in bytes moved (derived from spans, not timed): the shipped walk flushes 96.5% of the bytes from slabs
into `out`, the backward shift moves 91.0% of them again, and the chunk permutation moves at most another
96.5%. Tails are 3.5%.

## Account: why no station before the walk supplies (a) or (b)

The bzip2 block transmits exactly one positional datum, `orig_ptr`, which places the marked row at one end
of the cycle; front adds n, which places the other end. Every handoff before the emitter is indexed by row
(L order for symbols and records, F order for strips, retained rank for edges), and the map from row to
output position is what inversion computes. The construction resolves each retained row's word and
successor, which are local; the order of retained rows along the cycle, and hence (a) and every interior
anchor's position (b), exists only as the result of the dependent chase over `m ≈ n/8.8` retained rows. A
paid (a) is that chase retained (the code tapes: `cycle-ordered-slab-simd-open`,
`cycle-tape-emitter-i9`, `cycle-tape-i9-l3-crossover`, `aos4-packed32-direct-tape-open`). A paid exact (b) is
a list-ranking pass over the same chain (lens only, no spelling), which adds a second dependent traversal.
Neither is retention of something already paid.

## The one already-paid, retainable source: segment order, used once

The walk already learns, for free, everything a single placement needs: each segment's chunks and tail, and
the cycle order of segments (`ends[seg]`). The final post-RLE1 position must be made by a sequential pass in
any case (RLE1's count bytes shift everything after them). So pre-RLE1 placement is not needed at all: the
stitch is a second placement of bytes that RLE1 places anyway. Retaining the segment order and the slab
list, and letting RLE1 + CRC consume slabs in cycle order, removes the permutation and the shift without
supplying (b).

This is not new. `decoder-composition--adaptive-limit-slab-stitch-open` (M2, `unpermuted-slab-rle1-crc-assembly`)
built it exactly (`SliceRleCrcAssembler`, linked per-segment slabs; 210/210 bit-exact), cut held-out L2
read misses 37.6% and L3 write misses 18.1%, and tied its control on a one-thread Xeon (0.999–1.012×), with
the cause named: its standalone `has_quad` + `memcpy` scans each chunk twice where `unrle_avx2_2load`
scans once. It was never measured at eight workers on the i9, where the 108.71 ms receipt lives and where
L3 write traffic is the coupled cost. What has changed since: the 2x2 now exists, and this audit shows (b)
has no cheaper source than that assembly.

## Consequences for the 2x2 and the next action

- If the 2x2's (b) arm crosses 83.88 ms, its paid counterpart is not a (b) constructor but placement at RLE1
  from the retained segment order (M2 with a crate-internal one-pass fused `unrle` slice), which needs no new
  information. That is the next eligible validation: an i9 8-worker cell of M2-style assembly composed onto
  current master, registered as a frozen workstation recipe by whoever acquires it.
- If only (a) crosses, nothing upstream can supply it; it is the chase, and the open question is the chase's
  memory-level parallelism (the tape investigations), not retention.
- If (c) needs both, the same two facts hold separately.

## Scope

Wikidata only, three windows, Open-route quantities modelled from the shipped rules (`LIMIT = 16`,
`ANCHORS = 16`, `SLAB = 4096`) on every block regardless of Open admission. The permutation's moved bytes
are bounded, not modelled (they depend on lane interleaving). No timing; byte counts are not time.
