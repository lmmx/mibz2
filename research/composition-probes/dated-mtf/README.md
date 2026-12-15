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
