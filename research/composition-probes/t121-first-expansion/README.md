# First-expansion numbering of depth-three paired words

Frozen comparison at 8843eab9. Use the six admitted columns at 41c03a5b,
the COST.md reader, compiler flags and Callgrind cache geometry. Preserve the
route, record/part order, Step text, grammar sharing and left-first expansion.
Change only internal node IDs, child pairs and root references. Allow one
six-block run each for original, first-expansion and identity-remapping
control, plus correctness checks and recovery of failed executions. Compare
walk DLmr against Open's published 610,418. The gate passes at 457,813 or
fewer. Check encoded bytes against backwards LF and post-RLE1 bzip2 block
CRC against the six recorded header CRCs. Formation is free for this gate.

## Six-block result

First-expansion storage clears the formation-free locality gate by 48,257
misses. It saves 200,862 read misses (32.91%) against stock Open. Each block
improves against the original bounded layout. Block 2 still misses more than
Open. Counts below sum six fresh processes.

| Reader | Logical dependent lookups | Walk DLmr | Walk Ir |
|---|---:|---:|---:|
| Stock Open, frozen COST.md | 2,741,430 | 610,418 | 29.50M |
| Bounded depth 3, frozen COST.md | 4,631,317 | 582,620 | 360.66M |
| Bounded depth 3, original rerun | 4,631,317 | 582,581 | 360,663,201 |
| Identity remap control | 4,631,317 | 582,645 | 362,654,570 |
| First-expansion remap | 4,631,317 | 409,556 | 357,653,360 |

The numbering follows the existing Record.next cycle from the primary root,
then the recorded parts and each Step's left-first depth-first word traversal.
A repeated internal node keeps its first ID. Unvisited nodes retain their
relative order at the end. The permutation writes pairs back into the original
arena allocation, remaps both children and every Step root, and leaves all
inline handles and literal bytes fixed. The identity control performs the
traversal and remapping with original IDs. The original rerun differs from
the published walk by 39 misses. Both remaps finish inside the select phase,
before the read dump. As in COST.md, cache state carries across the boundary.

The read still spends 357.65M instructions traversing the route and spelling
the words, versus Open's 29.50M. Forming the paired route and grammar, finding
the order, rewriting references, allocating scratch and validating the product
also have to be paid. In this code the build takes 1,613,245,692 Ir including
layout, versus 1,584,194,913 in the original rerun and 49.416M for Open.
The gate establishes a locality opportunity with free formation. A paid
end-to-end implementation would need to recover these costs and establish
the effect of misses on elapsed time.

## Verification and reproduction

The 18 count runs and 18 Callgrind runs each matched the independent LF
output byte-for-byte. All six LF outputs matched the frozen Rust Open SHA-256.
Across 5,399,692 encoded bytes, RLE1 expansion yielded 5,399,938 decoded
bytes. The bzip2 CRC matched each recorded block header. Per-block digests,
CRCs and counters are in [replay.csv](replay.csv).

Follow the [COST.md setup](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/COST.md)
and obtain the six columns from the pinned data branch. With g++ 14.2.0,
libstdc++ and Valgrind 3.24.0 on Debian trixie amd64, run from the root
with a fresh scratch directory:

```sh
python3 -B research/composition-probes/t121-first-expansion/replay.py "$columns" "$work" --workers 3
```

The driver reuses COST.md's instrumented source, count build and Callgrind
runner. Read misses come from the read_bounded dump with 32 KiB 8-way D1,
256 KiB 4-way LL and 64-byte lines. Input SHA-256, per-block output equality,
header CRCs and logical counts are checked before reporting. Decoder Open
and the header CRCs come from open/open.csv and horizon/blocks.csv in the
same source tree. The full Callgrind dumps stay in the scratch directory.
