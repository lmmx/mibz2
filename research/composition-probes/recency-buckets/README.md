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

## Locked reader build

The isolated port of e uses only the default features and the pinned
release profile (fat LTO, 1 code generation unit). Both binaries are
built from 24e31f23eae03e645d765c00ce4c098171759837. The control's
crate and ab sources are unchanged from production 932299414300.
This time the cost includes opening the input, the production BzReader
and the consumer's hash. The child reports CPU and peak from getrusage,
subtracting the sampler's CPU by the usual ab convention. The inputs
decode to 32,000,000, 38,400,000, 55,563,809 and 209,700,196 bytes.
The 16 pre-timing SHA-256 readings (two widths, two binaries and four
files) agreed with external lbzip2. Each timed output matched that
corpus's preflight length and streaming hash. The schedule shuffles all
eight cells for each round and the order within cells is 10/11 balanced
after a warm pair. Warm-up is round 0. No measured pair was removed.

| Workers | File | Median wall ms | Wall ratio [95%] | CPU ratio [95%] | Wall wins |
|---:|---|---:|---:|---:|---:|
| 1 | random | 657.6 → 496.8 | 0.744 [0.714,0.776] | 0.742 [0.713,0.772] | 21/21 |
| 1 | records | 765.2 → 589.2 | 0.787 [0.750,0.827] | 0.790 [0.753,0.828] | 21/21 |
| 1 | text | 284.8 → 291.3 | 1.012 [0.972,1.053] | 1.013 [0.977,1.051] | 9/21 |
| 1 | Wikidata | 492.2 → 502.2 | 1.018 [0.972,1.067] | 1.018 [0.971,1.066] | 9/21 |
| 4 | random | 235.2 → 199.6 | 0.850 [0.804,0.899] | 0.794 [0.748,0.844] | 18/21 |
| 4 | records | 255.4 → 234.9 | 0.880 [0.825,0.939] | 0.809 [0.769,0.851] | 19/21 |
| 4 | text | 132.8 → 141.6 | 0.980 [0.899,1.068] | 0.967 [0.916,1.020] | 11/21 |
| 4 | Wikidata | 194.6 → 190.0 | 0.955 [0.865,1.054] | 0.980 [0.923,1.040] | 13/21 |

Both dense inputs are secondary. These results alone do not satisfy
PERFORMANCE-POLICY §2 rule 1. In particular the primary intervals span
1 and neither an improvement nor equivalence is established for them.
The 21-pair RSS column has a 48,692 KiB floor inherited from the Python
parent after reading a whole file to hash it. Ignore that column. The
replay now hashes incrementally. A separate peak series forks from a
small shell. During preflight and the first warmup a long independent
test was suspended to keep measured rounds free of competing test work.

Replay with the same inputs and a fresh directory below target.

```sh
T=../../../target/replay-buckets
python3 -B transfer.py "$T/stock" stock
python3 -B transfer.py "$T/candidate" recency
for side in stock candidate; do
    (cd "$T/$side" && cargo build --locked --release --example ab)
done
python3 -B reader.py "$T" D data/reread
python3 -B score.py data/reread/*.tsv
python3 -B reader.py "$T" D data/repeak --peak
python3 -B mutate.py "$T" data/remutations.json
```

In data/release the columns are round, arm, CPU and wall nanoseconds
(from ab's rounded seconds), peak KiB, output size, streaming hash,
run queue seconds, sampling seconds and last-byte seconds.

## Memory and safety

Eleven new pairs with a small fork parent gave these medians of per-child
peak RSS. The largest increase was 1.02 MiB on four-worker text. The
change uses a fixed queue on the stack and the caller's same reserved
output. Treat differences in parallel RSS as observations, since the
service's live jobs can vary.

| Input | 1 worker MiB | 4 workers MiB |
|---|---:|---:|
| random | 24.52 → 24.52 | 69.93 → 66.71 |
| records | 24.52 → 24.52 | 72.02 → 66.87 |
| text | 23.87 → 23.89 | 75.32 → 76.34 |
| Wikidata | 14.77 → 14.77 | 34.96 → 34.96 |

Run rss.py on data/peak for maxima as well. The independent eleven-pair
series also records wall and CPU. Its four dense wall ratios were
0.713, 0.828 at 1T and 0.814, 0.903 at 4T. The largest guard shift was
1T text at 1.057 [0.997,1.120]. Preserve this warning for transfer.

The candidate passed 256 release library tests under CPUs 0–3, with
six ignored. A separate test-only change makes the small test assert
actual AVX2 selection under Miri, fixing a constant-assertion lint.
Formatting and Clippy with warnings denied passed. Miri with strict
provenance and explicit AVX2 passed on the small test. The three
debug-asserting, overflow-checked fuzz modes gave zero failures in
49,803 classic, 596 pipeline and 1,101 read-api cases. The four
randomised streams refused in classic are the existing compatibility
exception. See data/fuzz-*.txt. The 1,920 paired reader calls in
mutate.py matched byte counts, SHA-256, streaming hash, error text,
kind and block, including prefixes delivered before failure, at both
widths. This includes block boundaries, concatenation, CRC and header
corruption, body bit flips and truncation. See data/mutation.json.
The total number of calls per mode in the timed fuzz loops will vary.

```sh
cd "$T/candidate"
taskset -c 0-3 cargo test --release --locked --lib
cargo fmt --all --check
cargo clippy --release --locked --lib --tests -- -D warnings
RUSTUP_TOOLCHAIN=nightly-2026-12-15 MIRIFLAGS=-Zmiri-strict-provenance \
 RUSTFLAGS='-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt,+sse4.2,+pclmulqdq' \
 cargo miri test --locked --lib -- mtf::recency::checks::small
cargo build --locked --profile fuzz --example fuzz
for mode in classic read-api pipeline; do
    taskset -c 0-3 target/fuzz/examples/fuzz 35 639187 "bad-$mode" "$mode"
done
```

The rank comparison's sign bias preserves unsigned order. The final
end is 255, so a rank in 1..255 always finds a live row at j ≤ 31.
An end of 255 never increments. Every increment is safe because only
ends below the current rank grow. A delete shortens just one row.
The active front starts empty, receives at most one byte per move and
is replaced on the sixteenth. No row exceeds 16, proving the pack
and local index bounds. recency.rs bounds all accesses even if an
invariant were wrong. All row padding is initialised. Integer SIMD
casts are by value, sizes match and there are no invalid bit patterns.
The sole vector-length operation follows the common success or error
exit. n advances only after initialising a complete run or literal
inside the borrowed spare slice. The vector does not move while the
slice exists. No error exposes an uninitialised suffix. The existing
Kernels guard is the only CPU capability relied upon. An independent
adversarial review remains necessary.

The prefix census in data/census.tsv uses the real compact scanner.
The selector was true on all 36 random and 43 records blocks. It was
false on all 52 text and 431 Wikidata blocks, including those served
by the run route before compact column MTF. The largest observed
256-code sample counts were 31 and 44 on the two guards against the
threshold of 128. Any shift there is outside the bucket loop itself.
This rules out unintended bucket activations, without distinguishing
code layout, contention and ordinary noise. Recreate with
`bash census.sh D`. Fields are file, zero-based block, compact bytes,
number of codes ≥33 in the first 256, same over the full block, sparse
256 count, and run-route eligibility. See [the transfer plan](TRANSFER.md).

The focused AVX2 test also detected five isolated code mutations in
mutants.py. Each changes a semantic result while retaining valid
memory accesses. The clean control passed. The five detected defects
were an underreported length, wrong patch rank, wrong run limit,
wrong head byte and a displaced pack origin. The compiled external
children passed the 24 untimed SHA-256 calls covering 1, 4 and 10
requested threads on this VM. A separate single local plumbing round
(zero settle, 1 ms prespin) through ab and the cooperative grid matcher
found 24 exact samples, two distinct binary digests, four expected
input digests and the same pin. It has no performance standing.

## Re-pin to the 0.5.33 decoder (18 December 2026)

The independent review of #3505 (GitHub review 6410075009, reviewer
instance 5bfc186b7f4f0379, at 3949c3e2) passed B5 for `recency.rs` and
returned NOT FIT TO QUEUE for one reason. The registered baseline
932299414300 predates three production changes (#3528, #3577, #3612).
#3577 changed `decode_owned`, which the streaming reader's workers
call, so the primary guard cells would have measured a superseded
decoder. This triggers the plan's own precondition.

Only the measured pins changed. The baseline role is now master
99dec351248253bd6bec1f6de26166b74b4d5dc1, whose `src`, `Cargo.*` and
`examples` match v0.5.33 and the reviewer's merged base c3e05c85
byte for byte. The candidate role is 29867a5d4a6b, that master merged
into this branch plus the pin text in [TRANSFER.md](TRANSFER.md).
`recency.rs`, `checks.rs`, `transfer.py`, `child.sh`, `inputs.py`,
the scorer, the decision rules, the three `.ab16` descriptors and
`data/release/identity.jsonl` are unchanged.

Untimed identity gate at the candidate on this VM (rustc 1.99.1):
`transfer.py` staged both arms and the needle still matched. The
locked release `ab` builds were stock `22ddb320d4fb…` and recency
`cce6ea515e1b…`. `ab gen 16` reproduced the pinned text, random and
records digests. All 18 child calls (2 arms × 3 inputs × 1, 4 and 10
threads, `AB_SHA256=1`) matched the reference length, hash and
SHA-256. Wikidata is absent on this VM. `child.sh` runs the same gate
over all four inputs on the i9 before the first sample.
