# Chronological move-to-front select

Executable training checkpoint, not a reader result. See [the frozen
screen](PROTOCOL.md) and [the raw data](data). Start with the
[stronger decoder](https://github.com/lmmx/mibz2/blob/3949c3e2b9e6b366e2dc81356873011e03c73bb4/research/composition-probes/recency-buckets/recency.rs).

The oracle pays for the end recurrence, a demanded group and offset,
exact RLE2, all writes and the histogram. It reads a supplied answer
byte for each literal. On the four training blocks of random and records
the CPU ratios were 0.623 and 0.660. This earned a real implementation.

Keep the current head separate. Append former heads to a chronological
array. Each group of 64 has one 64-bit live mask. All future locations
have their bits **set**. Each group end P is the largest MTF rank it
contains, including all more recent groups. At rank k select the first
end at least k, from young to old. The chosen position is the
(P − k)-th one in its live mask, counting from bit zero. This is
less than the live count even if this group contains future positions,
because those positions lie above every actual position. Remove one
bit using PDEP and XOR. Insert the old head by a byte store only.

Increment exactly the ends below k. This leaves the size of a selected
front group unchanged. Rotate in an empty group every 64 moves.
On reaching 2,048 positions pack exactly 255 survivors, oldest first.
The write cursor starts at one, never beyond the unread position,
because position zero stays unused. Set bits in 1..255 for the initial
alphabet tail in reverse order. No byte value has special meaning.

[dates.rs](dates.rs) worked. Outlining the rare pack with array arguments
in [separate.rs](separate.rs) still made LLVM reload the vector,
cursor and head from the stack for each rank. Moving the 2,304 bytes
away from those three fields in [split.rs](split.rs) kept them in
registers. The disassembly still shows the vector spill for a dynamic
end lookup. The median CPU for three passes fell to 56.00 and 55.81 ms.
The paired CPU ratios to #3505 were 0.806 and 0.843. Freeze split
for the two remaining block sets. Predict both CPU intervals below
one. No selection on held data. These are distinct from public wall
measurements, and the VM thread counter has coarse updates.

Run from this directory with Linux x86-64 AVX2/BMI2, Rust 1.99.1 and
Python 3.12 or newer. Put ab gen 16 inputs under I and builds under D.
Use a fresh subdirectory. Training uses the first four blocks. Hold
excludes those blocks. Columns are round (0 warm), arm (0 shipped,
1 #3505, 2 test), thread CPU and wall ns.

```sh
python3 -B stage.py "$D/split" split
for f in random records; do
    taskset -c 2 "$D/split/probe" "$I/$f.bz2" hold >"$D/hold-$f.tsv"
done
python3 -B score.py "$D"/hold-*.tsv
```

The intrinsics require AVX2 and BMI2. Any transfer requires independent
safety review. No production changes, queue work or adoption.

## Locked readers

**Stop both arms under the [reader rules](READER.md).** At one
thread dates alone did not establish a gain over #3505 on either
dense file. The combined reader cleared the dense tests but took a
clear loss on the four-thread Wikidata guard. Keep the exact stage,
the combination and that failure together.

The six executables cross stock, #3505 and this selection step with
ordinary LF or the #3509 distance walk. Production sources at the
comparison pins match. All [48 checks](data/reader/checks.jsonl)
agreed on full SHA-256, length and streaming hash. The recorded
[1,200 children](data/reader/rows.tsv) include all 48 warm observations.
Paired wall ratios for dates with distance, 24 measured rounds, follow.
Intervals are individual 95% log-t intervals.

| Input | Threads | Over production | Over #3505 | Over #3505 with distance |
|---|---:|---:|---:|---:|
| random | 1 | 0.660 [0.609, 0.715] | 0.965 [0.912, 1.021] | 0.958 [0.895, 1.026] |
| random | 4 | 0.784 [0.729, 0.843] | 0.878 [0.779, 0.989] | 0.932 [0.795, 1.094] |
| records | 1 | 0.711 [0.663, 0.763] | 0.924 [0.882, 0.968] | 0.922 [0.863, 0.986] |
| records | 4 | 0.787 [0.725, 0.855] | 0.959 [0.885, 1.039] | 0.948 [0.858, 1.047] |
| text | 1 | 0.960 [0.874, 1.054] | 0.963 [0.899, 1.031] | 1.017 [0.966, 1.072] |
| text | 4 | 0.971 [0.909, 1.037] | 0.938 [0.857, 1.026] | 0.957 [0.869, 1.054] |
| wiki | 1 | 1.056 [0.985, 1.133] | 0.985 [0.909, 1.068] | 0.990 [0.915, 1.072] |
| wiki | 4 | 1.105 [1.005, 1.213] | 1.070 [0.980, 1.169] | 1.014 [0.903, 1.139] |

At one thread the combined median fell from 677.8 to 452.3 ms on
random and from 753.35 to 533.1 ms on records. Both used about a fifth
less peak RSS. Conditional on dates, the distance step gained on
records and text at one thread. Neither one-thread lead over #3505
on random was established. All ratios including CPU, last-byte and
RSS are in [paid.txt](data/paid.txt). There were no median CPU or
RSS increases over 10% against the required controls.

### Where the regression occurs

Wikidata at four threads rose from 195.8 to 212.55 ms. A separate,
untimed [entry count](data/routes.txt) shows **zero** chronological
decodes and **zero** distance walks in that case. The AVX2 compact
site sees just 465 symbols. The fallback hook gets 198 tiny tables
totalling 8,895 rows. Open succeeds 233 times on 209,697,662 rows.
One thread differs and actually runs 37 distance walks. At both
widths every dense block reaches both changes.

In these exact binaries the Open flat induction and u16 spell have
unchanged sizes (0x3172 and 0x81a bytes) but both move by 0x34b0,
changing their alignment modulo 32. Open's caller invert_runs also
changes size from 0x1e62 to 0x1e31. These are distinguishable binary
layouts. This cannot distinguish layout cost, dispatch, scheduling
and sampling variation. The failed comparison stands.

### Reproduce

Use the four digest-pinned inputs under the names in reader.py,
rustc 1.99.1, and separate new directories under target. Fetch the
three research pins in build.py and stage.py. The measured campaign
reused unchanged stock, #3505 and #3509 builds and built the other
three from scratch. See [profile](data/flags.json).

```sh
for a in stock recency dates distance recency-lf dates-lf; do
    python3 -B build.py "$T" "$a" --build
done
python3 -B reader.py "$T" "$I" "$D/reader"
python3 -B readback.py "$D/reader"
python3 -B trace.py "$D/routes" "$I"
python3 -B mutants.py
python3 -B mutate.py "$T" "$D/errors.json"
```

All eight negative controls were detected. The [error comparison](data/errors.json)
agreed across four readers on 1,962 input and width pairs. See the
[author's safety argument](B5.md). Independent B5 remains required.
