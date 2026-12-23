# Backward search: design and frozen projection

*Claim `backward-search` (owner direction, 18 December 2026, prototype batch 2). Committed on
`prototype/backward-search` before any search code. The projection and the kill rule below are
frozen by this commit: later sections of the record cite them and do not edit them.*

## The mechanism

Answer a substring query `P` over a whole .bz2 without inverting most blocks. Each block
goes through the Huffman scan and `runs::front`, which yields the run records of the block's
BWT last column `L`: the representation Open's construction already reads. A table of
checkpoints taken every 64 records, for the bytes of `P` only, plus each byte's total (the `C`
array), supports backward search: two ranks per pattern byte, each a binary search to a
checkpoint and a scan of at most 64 records. #3674 measured this route at 0.21–0.31 of
`decode_block` for one query with the scan excluded.

The search answers about `T'`, the block's text after bzip2's first run-length stage (RLE1),
taken cyclically. The output `X` is RLE1-decoded `T'`. So the backward-search count is a
**filter**, not an answer, until it is proven exact. The route is:

1. **Filter** each block on a worker. A block whose filter is zero has no occurrence that starts
   and ends inside it: its count is exactly 0 (the proof is below).
2. **Verify** every block the filter passes by decoding it with the shipped per-block route
   (`decode_block_compact` on `open::SeqRouted`, CRC checked) and counting `P` in its bytes.
   False positives cost a decode. A false negative is impossible by construction.
3. **Seams.** Occurrences that cross a block boundary are resolved in order on the calling
   thread from each block's first output byte and a superset of its last output byte (below).
   A boundary that may hold one has the missing side decoded.
4. **Order.** Results arrive per block index and are emitted in file order by an in-order merge
   with a bounded reorder window, so lines come out in file order through the parallel path.

### Exactness, E1–E4

Write `P` as its maximal runs `r_1 … r_m`, run `r_i` of byte `c_i` and length `l_i`.
RLE1 writes each maximal run of `X` as groups `cccc n` (4 + n bytes, `n` in 0–255) followed by
at most three literal `c`s. A run of three or fewer bytes has exactly one representation (its
bytes). A run of four or more has several (`cccc\x04` and `cccc\x00cccc\x00` both decode to 8),
and libbzip2's choice is only one of them, so the filter must not assume it.

- **The core `S`.** Take `r_2 … r_{m-1}` while each is three or fewer bytes, and stop after the
  first four bytes of the first run of four or more (or of `r_m`). Every byte of `S` is a
  literal in `T'` and the bytes are contiguous there: each run of `S` starts after a different
  byte (or after a count byte, which resets the decoder's run counter), so no count byte can sit
  between them, and the first four bytes of any run are always literals.
- **The leading run `r_1`** depends on what precedes the occurrence. If the run of `X` holding it
  has three or fewer bytes, `r_1` is literal and adjacent to `S`, so `T'` contains
  `P_lit = r_1 · S`. Otherwise that run has four or more bytes, so `T'` contains a group
  `c_1 c_1 c_1 c_1`, and `S` still occurs.
- **Filter (E1).** A block is a candidate iff `count(P_lit) > 0`, or `count(S) > 0` and
  `count(c_1^4) > 0`. For `m = 1` (`P` is one run `c^l`): iff `count(c^min(l,4)) > 0`. Counts
  from RLE1 count bytes (#3674's 111 extra newlines) can only add false positives. Patterns of 4,
  5, 255, 256 and 260 equal bytes, and patterns that begin or end next to a run (`cy` after
  `ccccc`), are fixtures.
- **Wrap (E2).** Backward search counts occurrences in the cyclic rotation. Those crossing the
  origin can only add candidates: verified away.
- **Seams (E3).** An occurrence crossing the boundary between blocks `k` and `k+1` needs some
  split `P = A · B` (`A`, `B` non-empty) with `A` a suffix of `X_k` and `B` a prefix of
  `X_{k+1}`. `X_{k+1}[0] = T'[0] = F[orig_ptr]`, read from `C` in O(256); the first byte of a
  block is always a literal. `X_k`'s last byte is `T'[n-1] = L[orig_ptr]` if that is a literal,
  else the group byte `T'[n-2] = L[LF(orig_ptr)]`. Both are taken as a superset. The boundary is a
  seam candidate iff some `j` in 1..|P|-1 has `P[j-1]` in that set and `P[j] = X_{k+1}[0]`. A seam
  candidate has both sides decoded and is counted exactly. A boundary is never resolved by guess.
  `LF` needs a rank of a byte that may lie outside `P`'s alphabet. The same pass that builds the
  checkpoints therefore snapshots all 256 counts every 4,096 records (about 1 KiB each).
- **Streams, empty and runt blocks (E4).** `X` is the whole output, streams one after another,
  so seams cross stream ends too. A block of fewer than `2|P| + 8` rows (it may decode to fewer than
  `|P| - 1` bytes, so an occurrence could span three blocks) is always decoded.
- **Lines** are extracted from decoded blocks, reaching into neighbouring blocks (decoded on
  demand, from their recorded bit) for a line's start or end. Extracting by LF steps is the dead
  end rows 111 and 117 record, and it is not attempted.

**Count semantics.** `count` is the number of occurrences, overlapping ones included (`aa` occurs
twice in `aaa`), which is what backward search counts. The reference is the same definition
computed by memmem over the decoded output (`find` and advance by one). `-l` gives each block,
by global index, with the number of occurrences that *start* in it. Lines are the distinct
newline-terminated lines that contain or intersect an occurrence, in file order.

**Malformed input.** Every error the scan, `runs::front` or the chain finds is production's own
(the same functions; the parallel scan falls back to the serial scanner on anything its chain
does not accept). One class cannot match without inverting: a block whose symbols are valid but
whose computed CRC differs from the stored one. Only decoding finds it. The search checks the CRC
of every block it decodes. It does not check the CRC of a block it filters out. The API says so.
`verify_all` (decode every block) restores identical behaviour at a decode's cost. This is
measured and reported, not hidden.

## Budget: instructions and memory

The figures are from #3674 (`e1f06c29`, VM, one thread, one Wikidata copy of 431 blocks, 234 of
them full-size, median 61,054 run records and 899,985 rows each).

| stage | ms / copy | Ir / output byte | memory |
|---|--:|--:|--|
| Huffman scan (serial) | 54.1 | 1.70 | symbols, ~1.8 MB a block in flight |
| `runs::front` | 48.8 | 2.14 | records, ~120 KiB a block |
| checkpoints, one query (`"Q5"`) | 22.5–54.8 | 1.33 | 1–69 KiB a block, plus ~16 KiB of 256-way snapshots |
| search | 0.06–0.33 | ~0 | — |
| `decode_block` (verify, hit blocks only) | 333.3 × f | 12.62 × f | the shipped scratch |

## Frozen projection

The cells are Wikidata ×4 (`corpora/wikidata.bz2` concatenated four times: 1,724 blocks,
838.8 MB decoded) and `text_x4`. The baseline `B(W)` is `decode_parallel(data, W)`, then a
memmem pass over its output giving the same answer, both timed. The route's figure `S(W)` is the
search API's call for the same answer. The ratio is `S/B`, minima over repetitions.

The queries were named, and their block-hit fractions computed by decoding, before anything was
timed. They are full-size-block fractions; a copy's 197 runt blocks hold under 0.004% of its
bytes.

- **absent:** `Douglas Adams` (0 occurrences; 0 of 234 full-size blocks);
- **selective:** `Berlin` (34 occurrences a copy; 11 of 234 full-size blocks, 0.047);
- **dense:** `"P31"` (32,898 a copy; 233 of 234, 0.996).

The projections:

1. **Serial scan, VM, 4 workers** (the scan thread beside four workers on 4 vCPUs). The floor is
   the scan: about 216 ms for ×4. The workers need about (48.8 + 30) × 4 / 4 ≈ 80 ms each, plus
   `f` × 333 ms. Projected `B(4)` ≈ 390 ms decode plus ≈ 100 ms memmem, so ≈ 490 ms.
   - **selective:** `S` ≈ 225–250 ms, **ratio 0.45–0.55**. This is marginal, as the claim says.
   - **absent:** ratio 0.43–0.52.
   - **dense, lines:** ratio 0.95–1.15.
2. **Parallel scan (the pooled finder and chain), VM, 4 workers.** All the CPU work is spread
   over four threads: (54 + 80 + `f` × 333) × 4 / 4 per copy.
   - **selective:** ratio **0.28–0.38**.
   - **absent:** ratio 0.25–0.35.
3. **i9, 10 workers** (not measurable here). The shipped decode of Wikidata ×1 at 10 threads is
   about 50 ms (dead-ends row 140) and is near scanner-bound (rows 60, 62). With the serial scan
   the search sits near the scan's share: projected ratio 0.55–0.8, **fails**. With the parallel
   scan it is about (CPU / 10) / `B`: projected 0.25–0.4, passing if the VM's figure transfers.
4. **Crossover** (lines, verify on every hit; parallel scan, VM, 4 workers). The route loses to a
   full decode plus memmem past a full-size-block hit fraction of **0.6–0.85**. For count and
   `-l` with no certified counts, the crossover is the same. Certified counts that skip the verify
   decode would remove it, but only for blocks proven free of RLE1 interaction.
5. **Instructions per byte.** A selective search costs about 1.7 + 2.14 + 1.4 ≈ 5.3 Ir per
   decoded-equivalent byte, against about 14.6 for decode plus memmem. These are labelled per
   decoded-equivalent byte: the search never produces the bytes, so no GB/s figure is given.
6. **Register pressure.** The rank loop (a byte compare and an add over 64 records) and the
   checkpoint build loop are projected to have no spills in either build.

## Kill rule (copied from the claim, frozen)

Kill if the selective query's wall time is more than 0.5 of decode-plus-search (the shipped
parallel decoder plus memmem, same answer, same worker count) on whole Wikidata ×4. The VM
decides at its full-worker cell (4 workers) and may kill early; the i9 decides at 10 workers.
Either build failing is a failure. A prototype that cannot be made exact on E1–E4 is killed, not
reported as faster. Every selectivity and worker count, and the crossover hit rate, are reported
regardless. Nothing under the 8.5% floor counts as a win.

## Iterations planned (others may follow; each is recorded, kept or discarded)

- **i1:** serial scan (production's `Scanner`) feeding workers that filter and verify; in-order
  merge.
- **i2:** parallel scan from the pooled finder's candidates, the chain validated in order, falling
  back to i1 on anything the chain does not accept.
- **i3:** certified counts, skipping the verify decode for count and `-l` where a block provably
  has no RLE1 group of a byte of `P` and no count-byte hazard.
- Then tune: the checkpoint interval, reuse of the front's records in the verify decode, and the
  reorder window.

The cargo feature is **`bwt-search`**: off by default, std plus `memchr` (optional, enabled only
by the feature). The API is `mibz2::search::{count, blocks, lines}` with a `threads` argument, and
the example is `examples/bzgrep.rs` (`-c`, `-l`, lines by default).
