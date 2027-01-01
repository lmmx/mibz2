# Which operations actually disappeared?

Source overlay [IW.patch](IW.patch), code commit 119673c094dd8a2720f03fcf35e5bbd416e85509.
One combined variant. The two mechanisms affect disjoint loops and can be
identified in the profiles. Only the combination has a wall comparison.
No feature, dispatch, CPU policy, data dependency on the benchmark corpus,
additional allocation, new unsafe block or new unsafe function. The patch
**changes existing unsafe code**. It moves existing arena reads and stores,
deletes raw stores and changes the iteration of the existing AVX2 writer.
This calls for independent safety review before any production use.

## Induction

In the top order let x be the tail, y the bottom tail and px the top
predecessor of x. The old strict pop and insert on top first cleared
next(px) and then read next(y). These operations can alias when px is y.
In the new representation the successor of the register-held tail is
irrelevant. With distinct tails, y is interior on top. Read its successor
before the move. If that is x we have adjacency, the list is unchanged and
x stays the tail. Write the successor's predecessor first so that the final
write of x's predecessor wins even if those are the same address. Otherwise
splice x immediately after y and carry px. The bottom operation is symmetric.

At equality with distinct tails, replace y in top by x and drop y from
bottom. The same adjacency test works. A common tail pops on both sides
and reads no successor. In every case only the two last successors are
allowed to be stale. When a tail becomes interior again, the splice writes
its successor before any use. These values remain initialized in-range
labels throughout, and both final successor fields are explicitly cleared
with checked indexing, even on tape exhaustion. Empty lists close at zero.
The sentinel predecessors are restored as before. Widths stay in registers,
but the arena word is updated at each join so it can be read there at the
next head. An empty operand has the all-zero code, so OR is exact if at
least one is empty. The inline predicate has the same three bounds. Neither
the active tape nor the tape limit changes.

## Wiring

Each nonempty cursor slice contains a whole number of u16 ranks. Its end
is a chunk boundary, epoch boundary or both. The original refill routine
resolves both boundaries. In a nonempty iteration the reader consumes
`min(span, cur.len()/2)` ranks and passes the pre-advance slice and matching
epoch bits to the existing callback. The resulting subranges partition
the original destination, whose length is known to the caller. The chunk
is live throughout the callback. Both call sites now use the fragment's
offset and length. The existing checks still guard all full-width masked
accesses for small spans. For a length s > 16, offset i runs from zero
to s − 16 by increments of at most 16. Both 8-lane loads and stores thus
fit. Any overlap writes the same value from the same source. No additional
row, queue, temporary vector allocation or alignment promise is needed.
The scalar and wide routes retain their existing code.

## Measured costs

[Prices](prices.tsv) use the [frozen model](FORECAST.md). Stage totals use
all sites. The following examples use the sites above the 10k threshold
in [base D](base-D-wiki.tsv) and [IW D](IW-D-wiki.tsv).

* Sum the executing counts of `mov WORD PTR …,0x0` between the first and
  last BM8 sites. The two layouts go from 3,065,757 to zero on Wikidata
  and from 2,145,174 to zero on h06, exactly steps plus ties. Including
  other word-sized stores, D goes from 12,211,517 to 9,145,760 in that
  range on Wikidata. Two checked final clears per call are below the
  reporting threshold. A genuine store reduction survived code generation.
* The frozen 28.45M count of rsp operands used the elimination function's
  own attribution. That *understates* the spill risk. Counting its inlined
  helpers too (prices.py) gives 30.74M → 30.70M on wiki, and 22.46M →
  23.37M on h06. Two shifted node offsets are now stack-carried (ad176
  and ad187). LLVM emitted two empty tests again (ad19d, ad1a1), although
  the Rust source uses one predicate. The new memory reads also depend on
  the tail id. Neither hoped-for simplification paid as forecast.
* The vector callback does replace the slow path at crossings. In D the
  long writer's tiered tests and unrolled loop give way to a single
  add/compare/cmov feeding both addressing modes (62850–6287d). That
  recurrence executes 1,379,531 times. The backedge alone has 302,213
  simulated misses, more than the original three sites combined. The
  cursor now tests exhaustion and residual length on every fragment.
  Wiring Bc rises by 1.58M on wiki while its simulated misses fall by
  59k in D. Wiring instructions fall only 0.10% in D and rise 0.28% in J.
* Repricing the two actual stage totals yields 2.75M and 3.17M cycles
  per ordinary copy in D and J. At the original transfer assumption that
  is about 0.17% and 0.20% whole wall. These are post-profile estimates.
  The original joint prediction stays at 0.55%.

### How much is layout?

[sites.tsv](sites.tsv) is a post-profile sensitivity check. From the complete
stage totals subtract the executed `nop` family (including prefixed NOPs
and `xchg ax,ax`) visible in the instruction reports, then take base minus IW.
The 10k site threshold leaves cold padding in the totals. This estimate keeps
register moves and all other instructions. It does not change the frozen price
or decision rule.

|Input|Layout|Induction instructions saved|Wiring instructions saved|Both|
|---|---|---:|---:|---:|
|wiki|D|5,938,767|−954|5,937,813|
|wiki|J|5,938,309|−774|5,937,535|
|h06|D|2,865,970|978,002|3,843,972|
|h06|J|2,865,697|983,861|3,849,558|

On ordinary input the apparent sign change of wiring Ir disappears. The
split-band change saves effectively no instructions there. The 3,065,757
elided hot clears are about half the adjusted combined reduction. Callgrind
counts instructions, so these numbers do not directly measure micro-ops,
latency, physical branch prediction or memory stalls.

### Remaining opportunity

The E1 census gives 1,419,394 same-relation transitions among 2,286,207
noninitial wiki steps (62.1%) and 1,115,820 among 1,773,601 on h06 (62.9%).
Runs exist, but a repeated comparison outcome does not skip a splice. Each
strict pop still needs the new tail's width to decide whether another full
step fits. A repeated tie pops both sides and needs both new widths. Predicting
the common side or unrolling still has to verify those conditions. Even
perfect prediction of both original width branches on wiki D saves 928,007
simulated misses, priced at 0.82 wall points if free. All 567,398 remaining
empty-test misses in IW D price at 0.50. The three largest project_gaps
branches price at 0.48 after discount, before paying to construct a merge.
These are separate what-if estimates, not additive forecasts.

At the frozen discount five points would take 79.1 million priced cycles per
ordinary copy. Deleting all 4.01 million baseline simulated misses in the two
stages at zero cost buys about 56.1 million. With unchanged predictions it
would instead take about 316 million instructions out of 482 million. This
is a scale test inside the stated model, not a cycle bound on a different
algorithm or a physical CPU. The measured substitution is more than 50 times
smaller in instructions. A further pass would have to bypass major
parts of both construction and projection while keeping exact fallback
semantics. No such mechanism emerged from these counts.
