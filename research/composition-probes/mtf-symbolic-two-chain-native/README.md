# Two symbolic MTF chains in one thread do not pay at probe-kernel shapes

**Verdict: SCOPED STOP, twice (v1 and the registered v2 rescue), exact throughout.**
Investigation `decoder-composition--mtf-symbolic-two-chain-native` (PR #2495). Protocol frozen before
data in [PROTOCOL.md](PROTOCOL.md) (commit `ca9a44d2f5`); v1 verdict and the v2 amendment
frozen before v2 code (`f915fc8bb9`). Probe: [`src/main.rs`](src/main.rs) (moved from `examples/mtf_two_chain_probe.rs` into the lease; source unchanged)
(v1 kernel at `f915fc8bb9`, v2 at this record's commit). No `unsafe`, no production change.

## The mechanism

The 2 December symbolic-chunks reference (`decoder-composition--mtf-symbolic-chunks`) proved
in Python that a chunk of MTF/RLE2 symbols can be decoded on identity slot ids and renamed
afterwards, because moving a rank to the front acts on positions and so commutes with any
renaming of the labels (the S_256 action is equivariant). It left the native benefit
unmeasured. The natural native use inside one worker is instruction-level: split one block,
decode the second half symbolically *at the same time* as the first, interleaved symbol by
symbol, so the core has two independent list-update chains, then rename the second half
through the first chain's final list. The rename is a byte permutation, Knuth's MOR form
t_j = x_{j pi} (pf1a 7.1.3 p.50; inventory concept `mor-mxor-instructions`), at 256 entries.

## Results (431 Wikidata blocks, 24,979,299 symbols, 209,706,557 bytes; 15 rounds; medians)

| version | build | ship | one | two | two-seq | two/one | two/two-seq | verdict |
|---|---|---:|---:|---:|---:|---:|---:|---|
| v1 (16-byte `u128` head, per-byte rename) | default | 98.1 | 226.1 | 288.0 | | **1.274** | | STOP |
| v1 | JCC-32B | 96.3 | 232.5 | 287.6 | | **1.237** | | STOP |
| v2 (8-byte `u64` head, runs deferred) | default | 115.5 | 329.2 | 379.0 | 349.8 | **1.151** | 1.084 | STOP |
| v2 | JCC-32B | 103.5 | 305.3 | 360.8 | 321.3 | **1.182** | 1.123 | STOP |

Times are ms summed over blocks, one thread, this VM (`machine.txt`); raw rounds in
`v1-*.json` and `v2-*.json`. Exact: bytes, counts and length equal `mtf::mtf` on 431/431
blocks in every arm (one block has no admissible split and runs as one chain).

What the arms separate:

- **The split is lopsided in bytes.** The second chunk starts at the first literal past
  half the symbols. It then holds 50.0% of the symbols but 66.8% of the bytes: Wikidata's
  later symbols carry longer RUNA/RUNB runs. A per-byte rename (v1) therefore touches
  ~140 M bytes, which accounts for v1's whole loss.
- **Deferring runs makes the rename cheap but the mechanism still loses.** In v2 the second
  chain records each run as (offset, length, slot) and the rename touches only literals.
  Planning, pre-sizing and rename together cost +5..+6% (`two-seq / one`, chains run back to
  back).
- **Interleaving itself costs +8..+12%** (`two / two-seq`). The probe kernels have no
  latency chain worth overlapping. Their time goes to branches (RUNA/RUNB against literal;
  index below or above the register head) and to `memmove` for indices past the head. The
  index census explains why the head cannot fix that: of 15,148,085 literal indices, 52.4%
  are below 8, 84.8% below 16 and 98.5% below 32. Two interleaved branch streams and two
  memmove streams compete rather than overlap.

## Scope

Stopped: intra-block two-chain symbolic MTF/RLE2 as a single-thread ILP lever **at the
probe-kernel shapes** (scalar register head of 8 or 16 bytes plus an in-memory tail), on this
VM, on the primary corpus. Planning and deferred rename alone are cheap (+5..+6%).

Not stopped: a two-chain form of the **shipped** register-resident list (`mtf_avx2`: 32
bytes in two XMM registers, branch-free below 32, which covers 98.5% of Wikidata's
literals). It is 2.3-2.9x faster than the probe kernels. Whether it is latency-bound is
unknown. It would gain from a second chain only if it is.

**Next smallest informative action:** measure that before building anything. Run
`mtf_avx2` on the same block twice, interleaved, against twice sequentially. If interleaving
is not at least 15% faster, the mechanism is dead for production shapes too. The probe
needs new `unsafe` SIMD code, so it falls under B5 review if it ever leaves examples.

## Side finding: GF(2) run-folded CRC is inoperative on the primary corpus

The inventory's `cyclic-redundancy-check` record (pf1a p.51, eqs. (179)-(183)) suggests a
construction-avoiding CRC. CRC is GF(2)-linear, so the CRC of a run of m copies of c is
s * x^(8m) + M_m c mod P. A run's expanded bytes could then be skipped by one carry-less
multiply. The decisive operand is the share of decoded bytes produced by RLE1 run
extensions. On Wikidata it is 5,668 of 209,700,196 (**2.7e-5**, `rle1-run-share.txt`,
`rle1_run_share.py`). There is nothing to fold. The shipped CRC (`src/crc.rs`, PCLMULQDQ
folding plus slicing-by-16) and A9 stay as they are.

## What the Knuth inventory supplied, and what was missing

Operative (`spin-arb/knuth-fascicles` at `ad101d6546339a97a14dd160574455c075c5b760`):
`mor-mxor-instructions` (byte permutation as a matrix with permutation constants) framed
the rename, and `cyclic-redundancy-check` (table and MXOR forms of a GF(2) remainder)
framed the CRC side probe. Both records carry located, checkable method text.

Precise deficiencies that mattered here:

1. **The cost model cannot decide this question.** Every `cost` entry (47 in the
   concepts) is in Knuth's serial model: mems, oops and MMIX cycles. Whether two interleaved
   chains pay depends on latency against throughput, branch-misprediction structure and
   call overhead, and none of those is represented. The inventory could suggest the
   mechanism but could not predict the measured +8..+12% interleave loss. An operative
   record would carry, per method, its dependency-chain depth and its data-dependent
   branches.
2. **No move-to-front content.** Unit `v3:6.1` (self-organising files, Knuth's home of
   move-to-front and its analysis) holds only its algorithm labels from the index sheet:
   `defines = []` and no content. The decoder's A6a stage is exactly that structure. The
   index distribution above (52% below 8) is the quantity an MTF analysis would predict,
   and the inventory has nothing on it.
3. **No permutation-composition material.** `pf2b:7.2.1.2` lists generation algorithms
   (L, P, T and the rest) and their exercises, but no records of products, actions or
   equivariance of permutations. The symbolic-chunk argument, the renaming commuting with
   rank moves, came from the 2 December mibz2 record, not from the inventory.
