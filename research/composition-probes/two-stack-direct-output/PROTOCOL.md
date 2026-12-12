# Protocol: Two-Stack Decoder — Direct Output Evaluation

- **Claim / Investigation:** `decoder-composition--two-stack-direct-output`
- **Mechanism:** `two-stack-span-direct-output`
- **Pinned baseline:** `326bdb12618d252330d3ecc4d7080ab5060f3c8b` (`research/foundations/two-stacks/README.md`)
- **Fixed invariant:** The two-stack direction selector (`a <= c` forward, `a > c` backward in `stacks::Round`) is kept **completely unmodified** (included verbatim from `research/foundations/two-stacks/stack_read.hpp`) so results are independent of any companion construction-selector experiment.
- **Frozen:** 2026-12-12, prior to running any comparative timing screen.

## Research Question

In the `326bdb12` two-stack reference (`research/foundations/two-stacks/`), output evaluation builds multiple separate phrase/lookup/intermediate structures before delivering final decoded bytes:
1. `Reader<8>` packed view/prefix/skip tables (`front`, `back`, `prefix`, `upbytes`, `skip`, plus `prefix_up` DFS temporaries) over every wire state in `book.a` and every rule in `book.r`.
2. At threshold `t > 0`, a flat per-slot external transition array `step[m]` (8 bytes per external port slot) expanded from compact `Report{y, x, w, label}` spans.
3. A full-block pre-RLE1 buffer `s[0..n)` written in reverse (LF) order, reversed in place (`reverse(s)`), and then expanded by `finish(s)` (RLE1) into `plain`.

**Question:** Can the paired spans (`book.a` + `book.r` and `output` reports) write final RLE1-decoded, CRC-verified bytes directly without first building a separate phrase list (`Reader<8>` tables and/or `step[m]`), and without writing+reversing a full-block pre-RLE1 buffer? Specifically:
1. What decides **output order**, **output offsets**, and **RLE1 boundary state**?
2. What does eliminating each list force (a second walk on `down` paths, per-visit span lookup instead of `step[m]`, scalar pointer chasing instead of 8-byte packed jumps/unary skips, or an equivalent table), and what is its exact measured cost?

## Stage-1 Screening Contract (Small Pinned Wikidata Slice)

- **Input:** Window `w00` of pinned `wikidata.bz2` (full corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `w00.bin` SHA-256 `b03bd32b1e03616c73c10e12981a500ec4829f46b1040a48dcd4a55cb1cc7024`; `w00.bz2` SHA-256 `010e1c5f1099537ae7b989fd2d73280fb21b2f6d443ea909dd699c6eda809b24`; 37 blocks, 22 large blocks, 19,800,435 pre-RLE1 bytes, 19,800,013 post-RLE1 decoded bytes).
- **Thresholds tested:** `t ∈ {0, 1, 4, 8, 16}` (covering single-row `t=0` where `m=1` and Open-style `t=16` where `m=2.18M` on `w00`).
- **Arms (all compiled with `g++ -std=c++20 -O3`, matched consumer = exact `plain` output + bzip2 CRC-32 verification + wrapping 8-byte word fold):**
  - **`ref_packed`** (control): Unchanged `326bdb12` `Reader<8>` + `step[m]` + reversed `s` + `reverse(s)` + `finish(s)` + CRC-32 + fold.
  - **`direct_stream_flat`**: Eliminates `Reader<8>` tables and full-block `s`/`reverse(s)`; evaluates paired spans directly in strict forward left-to-right order into streaming RLE1+CRC, using an explicit `down` reversal stack (second walk on `down` paths) and `rev_step[m]` (FL order) at `t > 0`.
  - **`direct_slab_flat`**: Eliminates `Reader<8>` tables and full-block `s`/`reverse(s)`; uses a 32 KiB L1-hot pre-RLE1 slab so every subtree with `len <= 32 KiB` fills directly in forward decoded order in **one pass** (`up` left-to-right, `down` right-to-left, zero second walk), reserving the `down` reversal stack strictly for spine rules with `len > 32 KiB`; flushes each slab through batched RLE1+CRC carrying only `(last_byte, run_len, crc32)` across slab boundaries.
  - **`direct_slab_span`**: Same as `direct_slab_flat`, additionally eliminating `rev_step[m]` at `t > 0` by sorting compact `Report` spans by `x` and performing a per-visit span lookup (binary search) on each external port step.
- **Metrics measured separately per arm and threshold:**
  - Wall time (ms, median of 5 warm rounds after 1 warmup round, labelled as VM timing on 2-vCPU Xeon 2.30 GHz):
    - `setup_ms`: `Source` MTF-to-graph construction
    - `construct_ms`: `Solver` (two-stack construction, direction selector fixed)
    - `emit_prep_ms`: `Reader<8>` build + `step[m]` build (or `rev_step` / `Report` sort)
    - `emit_ms`: span evaluation (plus `reverse(s)` in control)
    - `deliver_ms`: RLE1 + CRC-32 + consumer fold (in streaming/slab arms, fused emission+delivery is reported both combined and separated via pre-RLE1-only vs full RLE1+CRC delta)
    - `total_ms`: full paid post-entropy wall time
  - Exact **temporary bytes written** (per phase: `Book`, `Reader` tables + temps, `step`/`terminal`/`down_stack`/`slab`, pre-RLE1 `s` + `reverse`, final `plain`).
  - Exact **operation counts**: total wire hops, recursive rule calls, `down` second-walk pushes & peak stack depth, external port visits, binary-search probes (for `direct_slab_span`), slab flushes.
- **Correctness gate:** Every arm must match `bzip2 -dc w00.bz2` byte-for-byte (exact SHA-256 and fold) AND verify every block's stored CRC-32 on all 37 blocks across all 5 thresholds.

## Stage-2 Promotion Rule (Full Corpus + Matched Fully Paid Wikidata ×4 vs Open)

- **Promising threshold:** If any direct-output arm either:
  1. Reduces **emission + delivery** (`emit_prep + emit + deliver`) or **total post-entropy wall** on `w00` relative to `ref_packed` while cutting temporary bytes written, **AND**
  2. Projects to a plausible competitor against `mibz2` Open (or reveals a structural trade-off worth pricing in Rust against Open),
  we verify exact bytes and CRCs across the full pinned `wikidata.bz2` corpus (all 431 blocks, 209,700,196 decoded bytes) and run a matched fully paid Wikidata ×4 comparison in Rust against `mibz2` Open (charging setup, copies, CRC, fallback and delivery; labelled VM timing, with i9 reference 151.92 ms and target 83.88 ms noted).
- **Workstation queue gate:** Only hand off an i9 candidate through the existing queue if a Rust direct-output candidate **wins** the matched fully paid Wikidata ×4 screen against Open (with exact bytes/CRCs and B5 safety). Do not run the workstation directly.
- **Budget:** 1.5 active work hours within the 2-hour hold.
