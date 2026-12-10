# Open's actual batch schedule on the six columns

[The checker](count.py) inserts counters in a temporary copy of the default Rust decoder. It uses the [same run preparation, driver and LF oracle](../../open/README.md) as the isolated Open profile. It counts batch events directly inside `lanes.rs` and compares the outputs, visit counts, rejected reads, hit probes, spelling counts and capacities with the independent post-walk replay and [previous profiles](../../open/open.csv). All six matched. The counters perturb code generation. No timing or cache data are taken from this executable.

From the repository root with rustc 1.99.1 and the [six columns](../../CHECKS.md) available in `$columns`, run

```sh
d=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/rounds/stock
work="$(mktemp -d)"
python3 -B "$d/count.py" "$columns" "$work/test" > "$work/open.csv"
cmp "$d/open.csv" "$work/open.csv"
```

## Edge recurrence and word emission

[Per-block counts](open.csv) refer to the four active lanes and 16 anchor segments. A productive group emits one visit per active lane. Every launch is counted separately because `start` emits the anchor word directly. Edge issue groups of widths 1, 2, 3 and 4 exclude launches.

| Event | Six blocks |
|---|---:|
| Launches | 96 |
| Successful groups of widths 1 / 2 / 3 / 4 | 26,453 / 31,994 / 11,946 / 192,254 |
| Productive groups | 262,743 |
| Of which at least one long descriptor | 49,341 |
| Visits / long words | 895,391 / 53,630 |
| Rejected groups / their issued reads | 89 / 338 |
| Final scalar `.any` checks | 6 |
| Scalar `hit` checks, including those at launch | 440 |

The total divided by four and rounded up gives 223,848. Rounding separately for six blocks gives 223,851. Under one successor step per active lane per tick, with segments indivisible, the sum over blocks of max(longest segment, ceil(visits/4)) is 231,846. These are capacity screens. Open's actual assignment and draining produce **262,743** productive groups. The first edges of the 96 segments have known addresses.

Two explicit models use this schedule. Both charge each control issue separately, for 89 + 6 + 440 = 535 ticks. The rejected groups have already fetched their edges. Further checks reread edges. The 192 tag set and clear operations lie outside both models.

* **Edge ticks** count one tick per productive group plus controls, or **263,278**. Word loads branch off this recurrence because the packed edge already gives the next address.
* **Blocking spelling ticks** impose a barrier before the next group. Charge the edge, then the length and inline slot or descriptor in parallel, then one more level for any out-of-line range in that group. This gives 2 × 262,743 + 49,341 = **574,827** productive ticks and **575,362** with controls. The serial spelling column applies the same rule to visits one by one, with no controls.

These models assume unit latency per addressed object, unlimited parallelism within each level and one request for the start of each range. They omit byte transfer, slab management, repeated descriptor reads on spills and stitching. A real core can overlap adjacent groups, hit in cache, or wait on bandwidth and control. Neither sum identifies exposed stalls.

## Construction

* First pass and setup consume 537,497 capped records for 509,269 maximal runs. Queued ranks are written by byte. The 20,170 thick strips are scattered into image order, which later indexes the strip array. Scanning image order supplies independent indices.
* The endpoint lists start with 50,162 nodes. **79,349** actual tail-pair iterations equal the logical step count on this sample. The sentinel yields two tail IDs. Their widths choose the update and their links locate neighbours. The next choice depends on the mutated lists. There are 104,410 pops, 25,061 cuts and 79,349 insertions. A pop reads a predecessor, a cut both links and an insert a successor. These suboperations overlap the tail iteration count. Both links may be packed in one word.
* The surviving bottom list takes 12,549 two-ended iterations and three single centres. The top traversal follows **25,101** node links to make 25,497 bands. A node can span several bytes' bands. Both traversals include an additional sentinel setup per list.
* Of 47,220 rules constructed, the reader of the construction grammar accesses rules dynamically during dictionary preparation. The dictionary makes 12,590 handle/byte probes and 10,595 content probes. The long-word stack sees 24,076 nonliteral rule accesses, including memo hits and short children. Other accesses such as short payload copies and length checks lie outside that last count.
* Forward wiring streams the bands and their queued ranks, follows 724 next-chunk links and writes 895,391 edges in spans. The following chunk depends on the current chunk ID. Distinct byte queues have separate heads.

The construction counts locate serial recurrences and indexed gathers. Adding the columns would count overlapping work more than once and would treat an entire list update as one memory read.

## Export the restored graph

[export.py](export.py) uses the original measurement harness with an added dump after the walk restores the anchor tags. It writes each file only after comparing both the stock output and a separate traversal of the dumped graph to the LF oracle. This traversal also checks that the marked cycle visits all retained ranks once on these inputs. Export and verification are outside all measurements.

```sh
python3 -B "$d/export.py" "$columns" "$work/export" "$work/dumps"
```

Each `<block>.bin` begins with three little-endian u32 fields giving the number of retained ranks, the marked rank and the code count. Next come two little-endian u32 fields per rank in rank order giving successor and code. Finally each code in ascending order has a little-endian u32 byte length followed immediately by its raw spelling bytes. There is no padding.
