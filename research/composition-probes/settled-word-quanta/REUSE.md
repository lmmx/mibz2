# F32. Spell and validate one replacement per repeated command

[Forty-two proposals](REUSE-PRICES.md) and the three implementation
choices were committed at 12099e106. Keep the [Offset](BATCH.md)
parent, including the full sequence of validated hits and the old
fallback. No production edit. [Source generator](reuse_trial.py)
asserts that every input to the change matches the earlier comparison.
Only the checked `interval_rle` editor changes. The output-code
namespace, post-edit short address selection and the CRC action
at the 128-byte boundary still work as before.

## What one replacement certifies

For validated hits in row order, edit one immutable dictionary
entry. Each operation writes the interval up to its position, skips
the count byte, then emits that many copies of the incoming letter.
Two operations at the same position of the same ID therefore use
the same count. A completed single-operation edit has length
`old_length + count - 1`. The length identifies a zero count even
if the letter differs. This is safe only **after** checking the
letter and the disjoint quartet rule for every original hit.
The next command can use the same result, including zero bytes.

* [NextZero](reuse_next.rs) consumes more singleton commands just
  after producing the result. It checks the following hit, if one
  exists, to reject a candidate with more than one operation.
* OneElseFull uses the same fast test, then handles a run of identical
  multi-operation edits when the newly produced row has two or more
  hits. Compare the complete ordered list of positions and letters.
  Every new hit must have the new row. Check both the number of
  available hits and the end of that row.
* [PriorZero](reuse_prior.rs) carries a singleton key to the beginning
  of the next command. A non-singleton invalidates the key. On a
  match, no append has intervened, so the last physical result is the
  correct one even on a third or later equal command.

In all three, one distinct row still consumes one unit of the
logical dictionary limit. Check the running expansion individually.
Log every original edge, including every alias, before overwriting.
Preserve each link's successor bits. The new ID always fits because
the physical dictionary cannot exceed its logical size. Later
placements at short widths still see every command in original order.
Aliasing two short results does not buy extra room in any width class.
Rollback restores each distinct row and truncates both buffers.
The long-word head and CRC contribution now need to be made only
once per shared result. Destination visits and their actual length
stay unchanged.

## Static cost test

The [held paper prices](results/f31/held.tsv) extend the F31
selection. Units below are estimated x4 **milliseconds saved** on the
ten-worker reference. Increments are against Offset on the same
split and layout. High charges the maximum branch exposure. Stress
discounts total credit to 90% and raises total charges to 125%.
The latter two columns use the lower of the two layouts.

| Proposal | Split | Paper D / J | After charges D / J | High increment | Total D / J | Stress total |
|---|---|---:|---:|---:|---:|---:|
| [NextZero](results/f32/nextzero-static.json) | train | 0.06520 / 0.06732 | 0.06343 / 0.06206 | 0.06121 | 0.99427 / 0.74367 | −0.863 |
| NextZero | held | 0.05984 / 0.06143 | 0.05814 / 0.05563 | 0.05462 | 0.76388 / 0.51871 | −1.064 |
| [OneElseFull](results/f32/oneelsefull-static.json) | train | 0.06510 / 0.06724 | 0.06289 / 0.05695 | 0.05601 | 0.99374 / 0.73856 | −0.871 |
| OneElseFull | held | 0.07101 / 0.07272 | 0.06902 / 0.06276 | 0.06142 | 0.77476 / 0.52585 | −1.059 |
| [PriorZero](results/f32/priorzero-static.json) | train | 0.06444 / 0.06656 | 0.05344 / 0.04926 | 0.04823 | 0.98429 / 0.73087 | −0.882 |
| PriorZero | held | 0.05920 / 0.06079 | 0.04718 / 0.04249 | 0.04139 | 0.75291 / 0.50557 | −1.083 |

The held leader is within the forecast of zero to 0.10 ms.
All three fall below their paper prices. The mixed variant gains
275 more replacements on held. It saves 101,246 products, compared
with 80,995 for the singleton. This takes the fraction saved from
36.01% to 36.79% or 36.63% respectively, including the cost of all
raw and edited seeds. Output reads saved stay at 39.36%. Neither
this ordering nor the extra 0.007 ms for a complete list changes
the submitted hardware design. It would need direct evidence of a
wall-time gain. None of these figures is elapsed time.

### What the compiler changed

[Compare](reuse_outer.py) each of the [six unobserved builds](results/f32/arms.jsonl)
with Offset, after normalizing local displacements and calls.
All 42 checked functions outside `edited_length` match. The
inner [path enumeration](reuse_paths.py) charges the longest
successful no-growth path at each choice. Include comparison
failures, loop exits, reached alignment instructions and each
additional iteration of an ordered comparison, even on a failed
attempt. A new single-hit repetition takes at most 71 / 73
instructions in NextZero, 75 / 77 in the mixed build and
79 / 81 in PriorZero. Include the terminal check and exit in
the full counts. Every ordinary body exceeds its reserve.
In [the carried-key build](reuse_carried.py) two new out-of-line
calls replace code in the ordinary path. Include the successful
paths inside both functions, even on zero count and empty gap.
Growth and exceptional handling are outside this estimate as
in F31. The same logical stop and fewer physical appends do
not require extra allocation capacity.

Before application, the compiler also changed the validation
code. [Pair](reuse_guard.py) non-failing branches through the
last clear of the rollback list. Check correspondence of call
sites and conditions, allowing reversed polarity. Let each part
cost its candidate instructions minus the old count. Remove DFS
return edges, take maximum cumulative differences at all
remaining nodes, then charge a return from u to v by the positive
part of `D[u] + cost[u] - D[v]`. The other edges cannot increase
this excess. Summing along a path telescopes to the terminal
distance plus the return charges. At each control site take the
most expensive such edge times an upper bound on its visits.
Charge different sites separately. Add any extra instructions
on return to the caller. Never turn a shorter path into credit
above the original paper price.

[Observe](reuse_trips.py) actual search and traversal populations
on the original capture. Compare all 431 block records and all
233 ordered hit lists to F30. [D](results/f32/trips-D.json) and
[J](results/f32/trips-J.json) agree. Search over the first four
locations cannot skip more than four positive-width words per
location. Each binary search there takes at most the ceiling of
log2 of the number of hits. All these Programs have hits. The
main lower-bound search took 58,297 steps on held, below 200,000.
Earlier overruns above 68,328 reserved instructions were zero
on D for NextZero and OneElseFull, and 71,694 and 157,636 on J.
For PriorZero they were 148,087 and 275,071. Prices include
these overruns separately from both ordinary and repeated work.
[Recompute the debits](reuse_verify.py) from the path receipts
without calling the [screen](reuse_screen.py).

## Exactness

Each candidate has [6,720 new boundary checks](reuse_limits.rs),
including near matches, mixed lists, the expansion limit, and a
late failure with multiple earlier aliases. Keep the previous
298 rollback and retry cases, 4,095 versus 4,096 empty edits
and 452 earlier boundaries. An [observer](reuse_witness.rs)
checks the immutable input and the complete result on every
edited row. A separate [projection](reuse_counts.py) uses
the old hit lists, dictionary and word visits to predict all
changed counts. Compare the fields including the actual x4
placements against Offset and require all other counts unchanged.

The [NextZero](results/f32/nextzero-exact.json),
[OneElseFull](results/f32/oneelsefull-exact.json) and
[PriorZero](results/f32/priorzero-exact.json) receipts each
match four builds. [All twelve](results/f32/final-audit.txt)
verify 5,681 blocks and 4,095 Programs per build including
Wikidata x4. Each checks the ten-worker direct path, the
public API and all 425 mutations. The overlapping outcomes
include 24 valid streams, 401 errors, 402 refusals and 198
budget queries. NextZero and PriorZero skip 177,784 of
226,680 commands on the eight external streams. OneElseFull
skips 184,392. No change to the
[single i9 attempt](i9/README.md).

```sh
python3 "$p/reuse_trial.py" code > "$SQ_DIR/f32-code.out"
python3 "$p/reuse_trial.py" verify > "$SQ_DIR/f32-verify-aot.out"
python3 "$p/reuse_trial.py" verify --portable > "$SQ_DIR/f32-verify-portable.out"
cp "$SQ_DIR/f32-code.out" "$p/results/f32/arms.jsonl"
python3 "$p/reuse_counts.py"
python3 "$p/reuse_outer.py" --strict
python3 "$p/reuse_trips.py"
python3 "$p/reuse_paths.py"
python3 "$p/reuse_guard.py"
python3 "$p/reuse_screen.py"
python3 "$p/reuse_verify.py"
python3 "$p/reuse_check.py"
python3 "$p/reuse_screen.py" --final
python3 "$p/reuse_verify.py" --final
```
