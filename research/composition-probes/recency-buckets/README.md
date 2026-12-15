# Recency buckets

Provisional executable result. One biased AVX2 byte per bucket holds
its cumulative end. Keep the current head outside the other 255 ranks.
On a move of rank k in 1..255 every bucket ending **before k** grows
its cumulative end by one. The first end at or above k names the only
bucket to remove a byte from. No byte value or bucket payload enters
the recurrence. See PROTOCOL.md before interpreting the measurements.

Each bucket stores up to 16 live bytes, right aligned. When P is its
exclusive end in the headless representation, the selected position
is 15+k-P. Shuffle that row alone. Append the previous head at the
new front using the updated first length. The front starts empty,
so a fresh bucket every 16 moves can never overflow, even if no local
removals happen. After 256 moves sweep the 32 rows from oldest to
newest, committing whole 16-byte writes whose padding is overwritten
by the next row. The right-to-left pack cannot overtake an unread row,
since no completed row contained more than 16 elements. RLE2 emits
copies of the current head without moving any list state.

Initial AVX2/JCC, pinned CPU 2, one warm pair and seven paired rounds
on all 36 random and 43 records blocks. Median CPU for the compact
MTF stage including output and counts fell from 408 to 272 ms and
457 to 328 ms. Paired geometric ratios 0.739 [0.612,0.894] and
0.769 [0.691,0.857]. Exact bytes and counts for all blocks. These are
local stage figures. Whole-reader confirmation and adversarial checks
are still required. No production, adoption or workstation claim.

For a stage replay from here, use a scratch directory D with random
and records files as in PROTOCOL.md. Use Rust 1.99.1 on x86-64 AVX2
and Python 3.12. Run `bash group.sh D has a` then
`taskset -c 2 D/a/probe D/random 500 7 1` and likewise for records.
Redirect each output to a separate file, then run score.py on them.

## First paid result

Separate release-optimised stock and integrated test executables,
Haswell target with 32-byte branch alignment, single worker, resident
compressed bytes through decode(), black-box consumption and drop.
CPU includes startup, file input and exit. Both SHA-256 hashes matched
independent lbzip2. Same branch, compilation settings and harness. The
test samples 256 ranks only when the compact Column decoder receives
at least 8192 symbols, taking buckets only for at least 128 large codes.
The comparison charges this dispatch and uses stock in all other cases.

| Local 15 paired rounds | Wall ms stock → test | Paired wall ratio [95%] | CPU ratio [95%] |
|---|---:|---:|---:|
| random | 794.85 → 595.25 | 0.760 [0.702,0.822] | 0.774 [0.716,0.836] |
| records | 779.85 → 692.77 | 0.897 [0.851,0.946] | 0.902 [0.858,0.947] |

Replay with `bash group.sh D has stock-has paid-a` followed by
`python3 paid.py D stock-has paid-a 1 15 rerun random records`.
Use a fresh label. The raw columns are round (zero is a warmup), arm,
process CPU ns, decode wall ns, peak KiB, output bytes and minor faults.
This is a development comparison. Four-worker exposure, native target,
guard workloads and adverse tests are pending.

## Direct deletion and output

The surviving form e packs in place at every 256th move. The front
insertion has no branch on the losing row. It writes directly into
reserved spare capacity. The old head is needed only for the byte
store, never for the next rank comparison. The compiler may store a
32-byte endpoint snapshot to read one dynamic element. Trying to
force that read into registers with a wide permute or equality and
horizontal sum, then trying to aggregate eight or sixteen literal
moves at a time did not justify the extra machinery. The files named
quick are single-block screens. All blocks with e, eleven paired
rounds, gave MTF CPU ratios 0.519 [0.434,0.621] on random and
0.605 [0.546,0.670] on records.

All the following measurements use separate stock and candidate
binaries on the same Xeon Platinum 8573C cloud host. All fifteen
non-warm pairs count in each cell. Wall is resident input through
released output, CPU is whole process, ratios are paired geometric
means with two-sided 95% log-t intervals. Results concern decode and
decode_parallel, not the streaming reader. The first two target
profiles include Haswell ISA with branch alignment and native code
without forced alignment, respectively.

| Profile and workers | Input | Median wall ms | Wall ratio [95%] | CPU ratio [95%] |
|---|---|---:|---:|---:|
| Haswell 1 | random | 687 → 569 | 0.788 [0.743,0.836] | 0.800 [0.757,0.846] |
| Haswell 1 | records | 882 → 648 | 0.781 [0.714,0.855] | 0.795 [0.725,0.870] |
| Haswell 1 | text | 318 → 329 | 1.020 [0.929,1.120] | 1.001 [0.924,1.084] |
| Haswell 1 | Wikidata | 591 → 585 | 0.987 [0.904,1.078] | 0.997 [0.918,1.082] |
| Native 1 | random | 635 → 472 | 0.731 [0.682,0.784] | 0.743 [0.699,0.790] |
| Native 1 | records | 750 → 572 | 0.754 [0.711,0.800] | 0.768 [0.726,0.813] |
| Native 1 | text | 319 → 335 | 1.023 [0.946,1.105] | 1.018 [0.944,1.097] |
| Native 1 | Wikidata | 592 → 598 | 1.024 [0.964,1.087] | 1.021 [0.963,1.083] |
| Haswell 4 | random | 247 → 216 | 0.881 [0.784,0.989] | 0.809 [0.747,0.877] |
| Haswell 4 | records | 282 → 246 | 0.874 [0.816,0.936] | 0.816 [0.757,0.880] |
| Haswell 4 | text | 149 → 152 | 1.029 [0.929,1.141] | 1.010 [0.910,1.120] |
| Haswell 4 | Wikidata | 273 → 265 | 0.963 [0.881,1.052] | 0.970 [0.896,1.050] |

Guards do not establish equivalence. Dense CPU gains persist at four
workers. Serial scan, scheduling and input pressure can hide part of
the gain in wall time. No inference about the workstation.

From this directory, use files random, records and text from the scale
16 generator in D, and name the standard Wikidata compressed input
wiki. Use lbzip2 on PATH. Replay with fresh output labels.

```sh
bash group.sh D has e stock-has paid-e proof-a proof-e proof-f proof-g
for form in a e f g; do D/proof-$form/probe; done
taskset -c 2 D/e/probe D/random 500 11 1
taskset -c 2 D/e/probe D/records 500 11 1
python3 paid.py D stock-has paid-e 1 15 repeat1 random records text wiki
python3 paid.py D stock-has paid-e 4 15 repeat4 random records text wiki
bash group.sh D nat stock-nat paid-e-nat
python3 paid.py D stock-nat paid-e-nat 1 15 repeatn random records text wiki
python3 score.py data/repeat*.tsv
```

Proof builds enable debug assertions and overflow checks. The tests
compare every live byte against explicit rotations, including 255
alternatives at each point of a complete 256-move cycle. For valid
patches the differential oracle is stock. For an invalid patch use
stock up to the previous patch and expect the ordering error unless
the valid prefix already failed. Check partial bytes and counts on
failure too. Each form passed 655,104 queue states and 6,974 compact
inputs (35,342,065 symbols). See data/proof.txt.

The isolated reader port in recency.rs adds checked array access,
narrowly scoped vector operations and a small interpreter test.
transfer.py reconstructs stock and candidate crates under target from
the same committed tree. It passes the actual slices supplied by the
scan-oracle interface. Reader timings and whole-stream checks follow
separately. No production source or schedule changes.
