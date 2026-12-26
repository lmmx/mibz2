# F7. The group fits. The original guard did not.

**There is no new i9 wall result.** The following are functional
tests and operation counts on 0.5.38, with both unobserved layouts
disassembled. These are grounds to spend or withhold an attempt.

## Carrying the proof

[Layout](layout.rs) renumbers the **sealed** dictionary immediately
before wiring. A band retains its source interval and destination.
Every interior metadata reference receives the same mapping. Neither
rewiring a second time nor chasing the codes a second time is necessary.

* DB8J permutes equal-sized slots and their width bytes. A short goes
  in the first part of the array. A LONG goes in the second. Every
  literal stays in its original slot. Replacement dictionary entries
  made by RLE1 follow the original entries. This gives one check
  against the end of the short prefix, including the slice bound.
* AC8J makes IDs below 8192 into an ordinal in a class of 512 cells,
  8 bytes each, with w−1 in the top bits for width w. Wider than 8
  takes two cells. Bytes beyond the private prefix of a short need
  only be initialized, because a full store advances by the exact
  width. Overflow, LONGs and edits use an ordinary dense suffix. Keep
  the ordinary slot and lens format as well as the packed view. The
  preflight keeps stock representation when even the conservative
  bound exceeds the reserved stop. If the sparse suffix fills during
  editing, the editor has restored the unedited image. Recover the
  original dense codes, retry the ordinary editor and use the stock
  emitter on success. On another refusal translate back and restore
  the original sparse image. The [capacity tests](layout_edges.rs)
  check the reserved boundary and both retry outcomes.

[Spelling](group.rs) takes eight sequential decisions with a shared
exception handler and no collective mask. In DB8J the offset is
extended from a byte. Enter a group only at 0–127, so even the eighth
store starts by 239. AC8J uses a 16-bit view. With at least 4,111
bytes remaining and a view of length 65,551, the largest initial
offset is 61,440. The 256th store can start no later than 65,520.
In both arms the maximum end of a speculative store stays inside
the assigned view. Every exception rebases. Last codes, including
an incomplete group, use the F4 exact implementation. A terminal
copy can never touch the next assigned output. The action sequence
and all fold mathematics remain J129.

## A failed route test and its repair

The first AC8J build passed all 431 raw blocks yet changed the
[acceptance of 46](results/f7/refusal.json). The pre-repair portable
and static D transcripts are identical. Block 38 is the first. Its
1,938 sealed entries became 8,439 slots. Its 18 rank bits leave
14 payload bits in Program, but a separate four-lane walker needs
the top bit as a tag and allows only 8,192 entries. Two pre-wiring
choices used that latter check for both clients. The slow rebuild
also took the wrong route, so the caller had to fall back completely.

[The repair](routing.rs) keeps the eligibility decision on the
original word count when constructing a deferred Program only.
The actual sparse count must independently pass the wide and
reserved-stop checks. In particular **no four-lane walk** can be
entered on that basis. Only the two constructors used by try_program
and try_program_ranks enable the metadata. The normal clients and
actual lane entry tests are unchanged. The full-code Program chase
limits only the rank half of an edge for memory safety. Remapping
never changes it. The two changed expressions, in safe Rust, decide
eligibility for forward wiring. The repair recovered all 46 Programs
(23 in each half) on the first new static D test. A synthetic strip
of markers would not have caught this problem.

## Machine audit

[Release builds](results/f7/arms.jsonl) and [routed
instructions](results/f7/routes.json), along with the [matching
controls](results/f4/arms.jsonl), use identical static features. A
route counts instructions and explicit stack references separately.
Read the extracted predicates with the source. A graph search can
also find syntactically possible paths that do not occur. In
particular a continuation in the source has n > 128, hence rounded
length at least 192. The branch skipping memcpy when rounded length
is ≤128 is unreachable for that continuation. Four YMM stores alone
do not prove an inlined continuation.

| Recurring path | Control D/J | AC8J D/J | DB8J D/J |
|---|---:|---:|---:|
| Eight short codes | 88 / 88 | 76 / 79 | 97 / 99 |
| Stack references in those eight | 0 / 0 | 0 / 0 | 3 / 3 |
| 17–64 bytes, first in a group | 57 / 58 | 70 / 73 | 77 / 81 |
| 65–127, same position | 54 / 55 | 70 / 73 | 77 / 81 |
| 129–191, excluding called body | 61 / 62 | 99 / 104 | 104 / 109 |
| Ordinary CRC, 64 bytes | 27 / 27 | 50–51 / 50–51 | 50–51 / 50–51 |

AC8J meets the short-instruction forecast. DB8J misses the 95 upper
bound and the two stack-reference limit. The compiler reloads both
dictionary bases and the prefix bound on each iteration. **Both**
have the forbidden memcpy on the continuation path. The CRC step
has eight BSWAPs, transfers into XMM registers, then eight PCLMULs.
The control uses four vector byte shuffles. The jump itself has a
101/102-instruction path. It is not charged the excess below.

## Coverage and cost

AC8J accidentally takes each page's remaining output as the entire
available view. Clamping the base can recover space earlier in that
page, never in the previous page. Thus 9.03% of short visits go to
its exact suffix on training, missing the <3% forecast. DB8J reaches
1.65%. Full group counts 1,180,576 and 1,277,812 both lie within the
forecast. The clamped view must be relative to the original block
for the full potential saving. The c06 external sample has 400 blocks,
368 Programs and 16.77% omission, within range. Both methods reduce
CRC reads there by only 14.01%. A 9-bit ordinal requires 963,293
extra short escapes on c06 before terminal effects.

[Costs](results/f7/prices.json) use the F7a rule in the log. Even
before charging any extra work in LONGs or CRC, the central estimates
turn negative. The last column charges 23 additional instructions
per ordinary scanned group and a lower estimate for small LONGs.
It grants the continuation call, jump excess and uncharged setup
for free. Savings are in **modelled wall-ms x4**, positive for faster.

| Arm | Wikidata | Paper D/J | With actual short groups and suffix | With CRC and small LONG debit |
|---|---|---:|---:|---:|
| AC8J | train | +0.797 / +0.783 | −0.527 / −0.744 | −1.487 / −1.766 |
| AC8J | held | +0.529 / +0.515 | −0.891 / −1.117 | −1.947 / −2.241 |
| DB8J | train | +0.758 / +0.752 | −0.607 / −0.759 | −1.817 / −2.074 |
| DB8J | held | +0.581 / +0.576 | −0.882 / −1.040 | −2.208 / −2.478 |

**Stop both implementations.** This says nothing conclusive about
how much elapsed time a better encoding could save. A stronger design
must remove the bias increment and separate exception-width read,
keep the accumulator in SIMD registers, and account for fallbacks
and extra copies at the producer.

## Reproduction

After the previous controls and fixtures, with SQ_DIR as before.
The F7 c06 census used the same existing F2 observer as c07. The
ordinary census command writes the same trace. Keep verifier and
unobserved outputs in separate trees. No timing commands.

```sh
python3 "$p/lab.py" --chunk c06
python3 "$p/census.py" --corpus c06
python3 "$p/geometry.py" --split c06 > "$SQ_DIR/geom-c06.json"
for split in held c07 c06
do
  python3 "$p/runs.py" --split "$split" > "$SQ_DIR/runs-$split.json"
done
python3 "$p/grouped.py" code > "$SQ_DIR/f7-code.out"
python3 "$p/grouped.py" verify
python3 "$p/grouped.py" verify --portable
python3 "$p/routes.py" > "$SQ_DIR/f7-routes.json"
python3 "$p/group_work.py"
python3 "$p/group_decision.py" --routes "$SQ_DIR/f7-routes.json"
```

## Complete verification

[Eight pinned verifier binaries](results/f7/verifiers.jsonl), [all
case comparisons](results/f7/mutants.txt), [AC8J](results/f7/verified-AC8J.txt)
and [DB8J](results/f7/verified-DB8J.txt) cover every decoded block in the
twelve windows, both distinct external chunks and the four-copy stream.
Each checked its direct result with ten workers, public result, reference
and scalar dispatch. All 311 assignments and the capacity cases passed.
Each 425-row case file is identical to the [control](results/f4/cases.tsv),
including 24 valid, 401 errors and 402 direct refusals. Every 4× copy
matches its x1 counterpart except for stream offsets, indices and the
state of already initialized buffers. Recomputed [operation counts](results/f7/work.json)
are identical between D and J and portable versus static builds. In
both arms, action counts, omission lengths, full steps, jumps and
products agree with F4 J129 block totals on train, held and c07.
The c06 forecasts for coverage and smaller savings hold too. Its two
arms admit all 368 Programs. These results leave the decision unchanged.
