# Source tile LF in 16 bits

**Stop at the paid screen.** Cutting a full table from 3,600,000
bytes to 2,162,688 including ramps gives useful dense results.
Construction on the text run-record path still costs more than
the walk saves. Neither training build qualified. No remaining
blocks timed, no reader test or workstation request.

## What fits

In a tile of 32,768 consecutive L rows let a symbol occur k times.
Its LF destinations are consecutive, even when the sources are
far apart. Group those occurrences into pages of at most 128.
The sum of ceil(k/128) over 256 letters is at most
floor((32768 + 256 × 127)/128) = 510. A 9-bit tag and 7-bit
ordinal suffice. At each tag store a biased destination with
the byte in its high eight bits. Adding the entire code modulo
2³² restores both. The only information from the source row
needed for this directory read is its tile number.

In [direct construction](construct.rs), initially give each symbol
its own page. Maintain a 16-bit cursor per symbol. Exhausting a page
installs the next one, with its cumulative destination recovered
from the previous base and the cursor at the seam. A tile can
complete at most 256 pages. Even the 512th allocated tag can only
become the **empty** cursor after the last row. Recover each
destination for the next tile and validate the final cursors against
the histogram. Encoded runs cross at most one page boundary per
tile piece. The output slack covers even the last overlapping store.

Use tag 511 for [segment starts](start.rs). In source order these
starts are a rotation of #3509's equispaced starts. For blocks of
131,072 rows or more the minimum spacing is 256, giving at most
128 starts per tile. The tag maps the local ordinal to a position
in a step-major grid of artificial rows. Move by 512 per step.
At the end of the batch the high part of the artificial row offset
is the overshoot and the low nine bits are the sorted start ID.
Undo the rotation. The existing epoch and reverse join are unchanged.

## What cost time

The packed layout needed two dependent loads with separate bounds
checks. Switching to two masked address spaces and rotating entries
cut the full loop from 783 instructions to 524 and from 65 branches
to one. See the [prepared protocol](PROTOCOL.md), [rescue](BOUNDED.md)
and [paid rules](PAID.md). This made the prepared representation
worth building directly from both decoder products.

The [first construction](CONSTRUCTION.md) missed on text. A single
revision uses [two 64-bit stores](fast.patch) for a short record.
Verified in the paid2-packed binary at 2771f and 27724. The first
untimed translation of the two words still emitted four short
stores plus one wide store. Passing the complete 128 bits through
a byte array made both stores wide before any timing.

| Input | CPU vs stock | CPU vs #3509 | Build only vs stock |
|---|---:|---:|---:|
| Text | 1.181 [1.056, 1.321] | 1.086 [0.943, 1.250] | 1.912 |
| Random | 0.866 [0.771, 0.973] | 0.902 [0.818, 0.995] | 1.058 |
| Records | 0.912 [0.856, 0.971] | 0.968 [0.889, 1.055] | 1.145 |

Ratios cover construction, scratch and full inversion, except the
last column. These are 12 paired training rounds, log-t 95%
intervals, first four eligible blocks on a Xeon Platinum 8573C VM.
The two dense builders are identical between builds. Their results
show the scatter one can get without changing the mechanism.
The text build median is 11.88 ms for three passes of four blocks,
against 7.36 ms in stock. The median total gap is 3.81 ms.

## Replay

From this directory, use Rust 1.99.1, GNU patch, Linux x86-64 with
Haswell features, Python 3.12 and a new T below the repo target.
Fetch #3509 at 6672431cec8cfab90df8cbe67ec9a8d4b002f10a.
I holds ab gen 16 inputs named text, random, records.

```sh
sha256sum -c <(sed "s|  |  $I/|" data/inputs.sha256)
python3 -B stage.py "$T/packed"
python3 -B stage.py "$T/bounded" --bounded
python3 -B stage.py "$T/paid1" --paid
python3 -B stage.py "$T/paid2" --fast
for a in packed bounded; do
    taskset -c 2 "$T/$a/probe" edges
    for f in text random records; do
        taskset -c 2 "$T/$a/probe" "$I/$f" >"$T/$a-$f.tsv"
    done
    python3 -B score.py "$T/$a"-*.tsv
done
for a in paid1 paid2; do
    taskset -c 2 "$T/$a/probe" test
    for f in text random records; do
        taskset -c 2 "$T/$a/probe" "$I/$f" train >"$T/$a/$f.tsv"
    done
    python3 -B compare.py "$T/$a"
done
```

Raw columns are round (zero warm), arm (stock 0, #3509 1, test 2),
thread CPU ns and wall ns. Paid rows add the scope at the front.
The paid summaries give name, scope, measure, reference, candidate
and reference medians in ms, paired geometric ratio and interval.
[All observations and checks](data) include 96 prepared edge cases
per build, 70 valid and 210 malformed construction checks per paid
build. Each prepared code and paid link is checked, including
unreachable rows. No new unsafe block, no production edit.
