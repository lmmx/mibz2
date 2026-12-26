# F24. What does a continued LONG still look up?

At [dictionary preparation](ordinal_ready.rs) the producer needs both
limits of a genuine, post-edit tape interval. It keeps the first 128
bytes and the length in a 130-byte head. For a larger word, the
[grouped visitor](ordinal_page.rs) needs the source offset again. The
F13/F17 version carries the CRC residue in the **other** half of that
same 16-byte descriptor. So moving the offset is useful only if the
extra head space, any address arithmetic, and the following CRC read
still pay together. A CRC hit cannot be valued as a miss avoided in
the copy. The later CRC might need to fetch the descriptor anyway.

## Evidence searched at a60552acc7

```sh
for terms in 'long head' 'word head' 'inline head' 'packed head' \
    'head class' 'tail class' 'conditional copy' 'head table' \
    'byte table' 'long slot' 'direct seal' 'code range' \
    'crc action' 'word layout' 'page tag' 'short class' \
    'width bins' 'width encoded' 'head length' 'post edit' \
    'fixed stripe' 'long branch' 'length decision' \
    'bounded tail' 'word bucket' 'extension copy' \
    'suffix lengths' 'rounded length' 'threshold 128' \
    'head pointer' 'length class' 'long table' 'stratified' \
    'power of two stride' 'seed row' 'skewed cache' \
    'word reordering' 'continued words' 'class split' \
    'continued long' 'split load' 'split loads' 'split-store' \
    'line alignment' 'word alignment' 'head alignment' \
    'aligned head' 'aligned copy' 'aligned long' 'aligned loads' \
    'length and offset' 'packed tail' 'tail offset' 'tail map' \
    'interior overlap' 'copy continuation' 'scalar continuation' \
    'inline long' 'overlapping copies' 'repeated split' \
    'head descriptor' 'direct continuation' \
    'eliminate remainder' 'padding tape'
do
    python3 frontier/tools/frontier.py evidence --limit 22 $terms
done
```

Relevant [stop records](../../../frontier/dead-ends.tsv) are
`Walk::run<4>` (#1312, stack cost concealed by the walk),
`deferred-tour-writer-cost` (an apparent win vanished on J),
`zero-outq-transfer` (plain inline LONG and SelfDesc16),
`long-visit-residual` (dispatch and first touch separated,
uniform-64 failed transfer) and `wired-link-encoding` (rebuilding a
code every hop costs more than changing a row saves). Stay on the
completed Program. Do not credit production page faults, changed
chase traffic or saved output allocation. The [F9 list](ORDINALS.md)
already covers using cell addresses for every LONG, and the F12
comparison includes unmodified tape with a separate descriptor.
Here the existing head and the threshold that triggers CRC are held
fixed. The question is what happens *past* that threshold.

## Source identity

[Replay](tail_census.py) the same admitted populations used for
[page accounting](BOUNDS.md). The regular dictionary appends the
payload when the entry is new. A dedup hit truncates the trial
append in [the seal](../../../src/open/endpoint/out_scratch_flat.rs).
The [editor](../../../src/open/interval_rle.rs) appends only LONG
payloads, in order. Both regions' byte sums match separately. The
sparse code suffix has one cell per raw LONG, plus **every** edited
entry. Small edits still occupy space after their edges are
redirected. A cumulative sum of committed LONG sizes, excluding the
current interval, gives its start. Treating all suffix entries as
large or removing the holes would give a different address.

Find the first LONG at or after each proved group start. Confirm
the code width, true destination, grouped start within its eight,
continuation condition, rounded line count and the same terminal
suffix as the compiled observer. Keep unreferenced words in the
cost of constructing the heads. The following are [identical in
D and J](results/f24/train.json) on the first 117 Programs.

| Quantity | Count | Check against forecast |
|---|---:|---|
| Active Programs | 113 | Same as F17 |
| Fast LONG heads | 776,661 | Same |
| Grouped continuations | 193,751 | Same |
| Copied 64-byte lines after a head | 551,225 | Same |
| Starts fitting 18 bits on all continued words | 113 Programs | 100%, within 97–100% |
| Starts fitting 16 bits on all continued words | 108 Programs | 95.6%, above 90% |
| One extra line | 57,137 | 29.49%, within 20–45% |
| Odd number of extra lines | 114,831 | 59.27%, within 40–65% |
| Word used more than four times | 189,237 visits | 97.67%, above 60% |

There are 34,515 records including 2,882 holes. In 1,491 fast
continuations the word comes after an edited short. Of the 9,400
large dictionary words, 133 have no grouped continuation. For the
other entries the sum of continuation payload *written to output*
is 29,235,227 bytes. Rounding each to 64 already transfers
35,278,400 bytes. Rounding to 128 adds another 7,349,184, changes
the existing maximum-width guard on 68 Programs and goes past
the initialized source padding on **11** grouped visits. Ending
a 128-byte pair on the old 64-byte boundary can instead begin
64 bytes earlier on an odd count. It overlaps the second half
of the word head, so both copies must write those same bytes.
The added bytes are still real work.

A 16-bit source start fails for 390 visits. The maximum dictionary
start of a continued word is 138,079 and maximum word length is
8,693. The table needs a secure escape for other input. A 32-bit
packed start and biased length can use 18 + 14 bits only when the
source start is proven below 262,144. A standalone copy of both
fields avoids truncation. Do not discard addresses of edited words,
read one byte beyond initialized padding or rely on an observed
maximum for correctness.

## Alignment

The receipt counts 32-byte loads crossing a 64-byte boundary by
record stride and by each base residue in 0, 16, 32, 48. The
starting 130-byte stride gives 1,450,762–1,452,404 crossings.
At stride 160 and **guaranteed** alignment 32 this becomes zero.
The four-base average for stride 160 without the guarantee is
776,661. These are possible line crossings for four consecutive
loads. They are not counters. For an ordinary Vec with weaker
alignment, those residues are a scenario only. More space can
introduce line reads for the length that the old stride avoided.
The destination and its split stores do not change.

```sh
python3 "$p/tail_census.py" --split train > "$SQ_DIR/f24-train.json"
cmp "$SQ_DIR/f24-train.json" "$p/results/f24/train.json"
```
