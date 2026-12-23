# Emit two-byte LF links straight from move-to-front selection

**On the VM, the complete one-thread 0.5.30 reader took 36% less time
on random data and 40% less on records.** The fastest earlier two-byte
reader also lost to this one, by 10% and 18% of its time. No resolved
effect on Wikidata or text. No decoder change in this checkout.

## Why a column can disappear

For a source row carrying byte c at its j-th occurrence, the stable LF
destination is C[c] + j, counting from zero. C is the prefix sum of
the final frequencies. We need j now and can find C later.

An MTF list has exactly one live entry per alphabet position. Give that
entry the code for its **next occurrence**. Selection writes the code
directly into the final two-byte link array, moves it to the head and
advances it. A zero run extends the head. One update serves both the
recency list and the occurrence count. The byte need never visit an
intermediate L array. No histogram lookup follows the dependent load of
the chosen entry. Even the alphabet map can wait until the block ends.

Each 32,768-row tile has 512 directory entries. A code consists of nine
bits of page number and seven bits of offset. At tile entry give every
alphabet position one private page. At each multiple of 128 occurrences
the owner takes a new page. There are at most 256 spills, including
an empty next page exactly at the end. Tag 511 can be allocated only
after row 32,768 has been emitted, so the walk can still use it for its
anchors. The last page of every owner is recovered by packing the live
list at the tile boundary. Reassign page numbers in unchanged MTF order.

During construction the directory holds an ordinal in the top byte
and a biased occurrence number minus the local code below it.
The bias 65,536 covers any 16-bit subtraction. Bias plus 900,000 still
fits in 24 bits. A single wrapping correction per directory entry
substitutes the actual byte and its prefix sum, and removes the bias.
Adding the stored code and rotating by eight then gives exactly the
ordinary 32-bit LF entry. The padded arrays occupy 2,162,688 bytes.
When two used names map to the same byte, retire via the earlier
chronological column and stable builder. Unused duplicate names need
no fallback.

## What made it work

1. [v1a](origin.rs) deferred the page origins but left a second
   dependent lookup on the chosen byte. It missed the build target.
2. [c1](cursor.rs) put the advancing code inside the list. It removed
   that second lookup but still did too much group bookkeeping per move.
3. [g1](groups.rs) intersects the next 64-move boundary with the tile
   and patch boundaries. Keep the group index constant, stop at a digit
   and rotate only at a crossed boundary. See [the two repairs](CARRY.md).

The [held-out stage check](data/g1-hold.scores) covers 71 blocks after
the first four of each dense input. All 63,200,162 links and raw bytes
matched. Combined MTF through inversion CPU relative to the previous
two-byte path was .781 [.749,.815] on random and .760 [.702,.822] on
records. The same metric against stock was .445 and .488.
[Protocol](PROTOCOL.md) and [binary pins](data/binaries.sha256).

## Complete reader, including scan and delivery

The [decision](READERS.md) preceded timing. The [eight builds](locked.sha256)
were frozen at fea9db821e6dbe1e3cc245febfd57e4dfa35a199. Each process
decoded a real bzip2 stream through the public reader. All 64 SHA-256
preflights passed against independent references. All 1,536 timed runs
and 64 warmups returned the expected length and output hash. No exclusions.

Xeon Platinum 8573C VM, four CPU quota. CPU 2 at one thread, 0–3 at
four. Rust 1.99.1, locked default release profile. Medians in ms.
Ratios are fused / control, geometric means over 24 paired rounds
with 95% log t intervals. RSS is a ratio of median peaks.

| Input | T | Stock | Fused | Wall ratio [95%] | CPU | RSS | Wins |
|---|---:|---:|---:|---|---:|---:|---:|
| Random | 1 | 560.65 | 360.55 | .636 [.619,.654] | .632 | .758 | 24 |
| Records | 1 | 679.85 | 412.90 | .603 [.584,.624] | .609 | .747 | 24 |
| Random | 4 | 228.60 | 169.55 | .782 [.705,.867] | .621 | .744 | 22 |
| Records | 4 | 255.30 | 200.65 | .781 [.739,.824] | .608 | .717 | 23 |
| Text | 1 | 253.20 | 247.05 | .995 [.955,1.036] | .994 | 1.004 | 15 |
| Text | 4 | 132.15 | 135.50 | 1.002 [.919,1.093] | .985 | .977 | 12 |
| Wikidata | 1 | 442.70 | 446.05 | .992 [.947,1.039] | .997 | 1.005 | 11 |
| Wikidata | 4 | 188.50 | 178.85 | .932 [.843,1.029] | .973 | .998 | 12 |

### One-thread wall against the other implementations

| Control | Random | Records |
|---|---|---|
| #3505 recency | .805 [.775,.837] | .751 [.710,.795] |
| #3510 chronological | .841 [.812,.871] | .792 [.752,.835] |
| Chronological + #3509 | .859 [.822,.899] | .789 [.738,.844] |
| Chronological + #3513 | .904 [.874,.935] | .817 [.756,.883] |
| Grouped, ordinary bytes | .890 [.834,.950] | .819 [.755,.888] |
| Grouped, ordinary bytes + #3509 | .893 [.834,.955] | .846 [.806,.889] |

Both simpler grouped controls beat stock but failed their own dated-control
test. Against dated16, group points were 1.016 and .998, group-lf 1.013
and .966. At four threads the fused wall intervals against both dated16
and group-lf include one despite CPU improvements against both. Keep
the serial scanner in the comparison. None of the three candidates had
a clear wall loss against stock or dates or crossed the 10% cost flags.

[All contrasts](data/readers.txt), including intervals, last byte, RSS,
and [all observations](data/reader/rows.tsv). The next step is the
[physical comparison](TRANSFER.md). This result cannot qualify
standalone adoption on the primary workloads.

## Reproduction and review

The four transfer builds can be reproduced from this checkout alone.
Generated source digests are independent of build directories.
The staged tree includes the test modules and identical stock harness.
The private bridge in [overlay.py](overlay.py) and [readers.rs](readers.rs)
only enables this experiment in non-forced column decoders on AVX2 +
BMI2 x86-64. It starts at 131,072 compact symbols, at most 900,000
output rows, and at least 128 values ≥33 among the first 256.
Existing run routes take precedence. The bridge has a default opt-out
and is internal to the staged crate. It is not a proposed public API.

~~~sh
p=research/composition-probes/deferred-lf-origin
root=$PWD
cd "$p"
python3 -B readback.py data/reader | cmp - data/readers.txt
python3 -B mutants.py
for a in stock dated16 group-lf fused
do
  dest="$root/target/carried-replay/$a"
  python3 -B transfer.py "$dest" "$a"
  (cd "$dest" && cargo build --release --locked --example ab)
done
~~~

The historical eight-arm and construction drivers additionally need
the git objects named by [stage.py](stage.py) and [build.py](build.py).
Fetch missing objects by their full SHA. Use fresh target directories.
The measurements in this record remain frozen.

~~~sh
u="$root/target/lf-origin"
python3 -B stage.py "$u/g1" groups
"$u/g1/probe" test
python3 -B validate.py "$u/test" --arm fused
(cd "$u/test/fused" && cargo test --locked --release --lib)
~~~

[Safety scope and test detail](SAFETY.md). Independent review is
required before a queue signal or integration.
