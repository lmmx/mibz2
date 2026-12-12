# Evaluation in retained time

[Prior question](PLAN.md) · [Machine](order.rs) · [Archive integration](patch.py)

Consider a permutation with words. Project a walk to its string of
literal letters with one dummy character per other edge, and a list of
pairs (index, payload) for the other edges. Index is in the projected
string. The list is computed using concatenation, translating indices
in the right factor by the length of the left projection. It has the
same product whatever the payload lengths. Evaluation is substitution
at the indicated indices. An empty substitution is legal. Truncating
at a projected index simply discards the rest of the projection and
all substitutions with larger or equal indices. No right-side lengths
are needed for this operation. The primary is still a hard cut. The
[earlier seam test](../diagonal/SEAMS.md) can assign the final payload
at any occurrence before this computation begins.

In the archived construction on ordinary large blocks a word ID below
256 spells that byte directly. The high half of a 16-bit value can
therefore serve as the hole predicate. Keep a tile of four visits per
active path. Start with four paths from the 16 tagged ranks sampled by
the archived decoder. Do four steps per path, OR-ing the tags on the
next rows. This evaluates speculative steps from valid permutation
indices only. On the first hit, save every active lane's span of tiles.
Re-read at most its last four links to find the **first** tag and trim
that span accordingly. Continue the unfinished lanes, starting other
segments on the finished lanes. Each batch ends at least one segment,
so at most 64 spans and at most ceil(m/4) + 64 tiles are needed. The
table is reused per worker. This is additional scratch of about 2m bytes
and goes beyond the archived slab budget. Stitch **the spans** by the
tagged end permutation. Require all 16 on one orbit and m visits.
A permutation partitions its anchored orbits into exactly these first
returns, so there is no unobserved port at acceptance. Verify the final
byte count too. On the ordinary path a missing internal component would
reduce that count, since its pre-RLE1 spelling is nonempty. The seam
path separately checks encoded area before applying edits.

The masked evaluator tests all four high bytes by adding 127 in each
high half and retaining their high bits. All live IDs are below 32768.
It writes the low bytes with safe overrun into 16 bytes of slack,
advances to each flag with a trailing-zero count and writes the real
word there. Each following write overwrites only uncommitted bytes.
Partial tiles at the ends use ordinary slot reads. A checkerboard
of literal and nonliteral slots can cost more instructions than an
ordinary write per slot. The sequential evaluator reads every slot.
Neither does an in-place permutation or shift of materialized output.
Both recover the exact order of **one ID per return**. Neither solves
the [inverse design question](PLAN.md) of avoiding that order.

The ordinary trial is in the archived lane path with native fallback
on refusal. The combined version runs the prior seam experiment in its
own thread-local kernel and uses the new order test instead of the old
segmented evaluator. It calls the original pipeline on refusal. This
charges that experimental integration. No production edits. The
safety argument assumes the same kernel invariants as the parent,
including in-range decoded edges, word indices and dictionary offsets.
No untrusted graph API is provided.

## Evidence

[Forced tests](tests.rs) and [results](tests.txt) of both evaluators
with overflow checking. Reversed, random, increasing and very short first
segments, extreme IDs, zero payloads, invalid components and wrong lengths.
The two initial experimental binaries, combined, both diagnostic builds and
the control are tested bytewise on x1 against bzip2. The native and combined
diagnostics separately report all 233 large blocks through the new path.
The corresponding [ordinary](rows.csv) and [edited](edits.csv) counts
sum to these figures. Letter classes count occurrences, not slots.

| Projected visits | Ordinary | Edited |
|---|---:|---:|
| Output bytes before subsequent phases | 209,697,662 | 209,691,304 |
| Visits | 26,567,581 | 26,567,581 |
| Tiles including unused speculative positions | 6,643,309 | 6,643,309 |
| Slots in dictionaries, including literal alphabet | 246,680 | 258,145 |
| Direct byte | 21,672,913 | 21,668,071 |
| Empty substitution | 0 | 3,989 |
| Other one or two | 860,822 | 861,151 |
| Three or four | 812,321 | 812,482 |
| Five through eight | 934,987 | 935,127 |
| Nine through sixteen | 578,405 | 578,710 |
| Greater than sixteen | 1,708,133 | 1,708,051 |

Thus there are 53,146,472 bytes in the occupied tiles over the large
blocks. On one block as many as 57,906 tiles (463,248 bytes) are used.
They displace the slab shuffle. They coexist with the ordinary edges.
The separate [masked](earlycert.txt) and [combined](certify.txt) release
checks verify all 838,800,784 bytes and block lengths, no pool fallback
at 1, 3 and 9 workers. This is a different assertion from the diagnostic
admission checks. [Generated and altered streams](robust.txt) compare
the regular archived Open, masked, sequential and combined paths, including
their normal fallback. No proof about all malformed inputs.

### Instruction references

Callgrind 3.24 x1 on the Xeon VM. Inclusive counts, three-worker verify
driver including output, separate from elapsed trials. CPU features under
Valgrind do not match the native CPU, particularly for RLE1.

| Variant | Order | Evaluation | Both including setup | Program |
|---|---:|---:|---:|---:|
| [Archived Open](open.ir) | combined | combined | 935,865,973 | 3,816,297,697 |
| [Sequential](sequential.ir) | 320,827,259 | 686,062,056 | 1,008,331,048 | 3,881,534,086 |
| [Masked](masked.ir) | 320,827,259 | 639,690,696 | 961,960,471 | 3,841,478,381 |
| [Seams on previous evaluator](seams.ir) | combined | combined | — | 3,648,546,139 |
| [Seams with sequential](combined.ir) | 320,827,259 | 686,062,361 | — | 3,733,371,276 |

The new order test costs about 12 instructions per visit alone.
Resolving literals by mask saves 46M in the second phase but leaves
the sum larger than the original fused walk. Replacing dense RLE1 in
either evaluation does improve this particular program count.

### End to end

Paid pooled decode of the pinned x4 stream with actual block and combined
CRCs, length and the same ordered fold as the earlier trials. One process
per sample. Each trial has one warmup round. The two initial screens
have six counted rounds, positions rotated and reversed halfway.
The better three-worker timing arm in the first screen determines which
writer to carry forward. [Driver](measure.py), [first sample](raw.csv)
and [second sample](combotime.csv). Median paired ratios to Open.

| Screen | 1 | 3 | 9 |
|---|---:|---:|---:|
| 1 sequential | 1.0074 | 0.9636 | 0.9666 |
| 1 masked | 1.0367 | 1.0894 | 1.0093 |
| 2 sequential | 1.0448 | 1.0185 | 0.9510 |
| 2 combined | 0.9911 | 0.8625 | 0.9237 |

The shared VM has five visible logical CPUs with a four-core quota.
An apparent large interaction at three workers motivated a further
[balanced four-way screen](cross.py), with child processes confined to
CPUs 0 through 3, groups of four rounds each balancing position and
directed immediate predecessor within a round. Same library and driver
flags for all arms. [All 16 counted rounds](cross.csv) and [summary](cross.txt).

| Variant | Wall median | Range | Rounds below control | CPU median |
|---|---:|---:|---:|---:|
| Seams | 0.9806 | 0.753–1.351 | 10 | 0.9727 |
| Sequential | 1.0026 | 0.808–1.536 | 7 | 0.9968 |
| Combined | 0.9646 | 0.709–1.332 | 11 | 0.9592 |
| Combined × Open / (seams × sequential) | 0.9909 | 0.576–1.716 | 10 | 0.9955 |

CPU means child process user and system consumption, including startup.
Each wall number uses only timed decoding and the fold. Ratios vary
too widely to regard a few percent as persuasive or to infer an
interaction. The very low three-worker ratio of the previous screen did
not reproduce. No i9 measurements. I would change the obligation to
order an element per visit before doing more work on the writer.

## Replay

Use the directory of this note, absolute scratch paths w and s for the
two archives, and data from [fixture preparation](../diagonal/replay.sh).
Use rustc 1.99.1. Building combined leaves an unused earlier test function
in its scratch tree. No production files are changed. For a different
current working directory, first change here.

~~~sh
bash build.sh "$w"
python3 measure.py "$w" "$data" open sequential masked > "$w/raw.csv"
cmp rows.csv "$w/masked.csv"
bash ../diagonal/certify.sh "$w" "$data" | diff earlycert.txt -
bash build.sh "$w" combined
bash ../diagonal/certify.sh "$w" "$data" | diff certify.txt -
python3 ../diagonal/robust.py "$w"/{open,sequential,masked,combined} | diff robust.txt -
python3 measure.py "$w" "$data" open sequential combined > "$w/combotime.csv"
cmp edits.csv "$w/combined.csv"
bash ../diagonal/grammar.sh "$s"
rustc --edition=2021 -C opt-level=3 -C codegen-units=1 "$PWD/../diagonal/bench.rs" --extern "mibz2=$s/libmibz2.rlib" -o "$w/seams"
python3 cross.py "$w" "$w" "$data" > "$w/cross.csv"
python3 cross.py "$w/cross.csv"
for arm in sequential masked
do
  rustc --edition=2021 -O -C overflow-checks=true --cfg "$arm" tests.rs -o "$w/check"
  "$w/check" | diff tests.txt -
done
cd "$w"
for arm in sequential masked combined open seams
do
  valgrind --tool=callgrind --callgrind-out-file="$arm.cg" "./$arm" "$data/wiki.bz2" verify "$arm.b"
  cmp "$arm.b" gold
  callgrind_annotate --inclusive=yes --auto=no "$arm.cg" | head -65
done
~~~
