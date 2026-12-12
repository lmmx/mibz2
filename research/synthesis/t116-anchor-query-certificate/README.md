# T116: paid queries on the anchor witness

## Frozen question and decision rule — before measurements

At source master `6a77f0a84d2e9cb93c20c315baa6df849e63e77d`, read
`cdc749ef`, `adb22ddb`, and the 13:39 / 13:55 replies. The anchor witness
proves that anchors and unordered segment rank sets cannot select an optimal
order. Does that imply that selection needs a full interior-trace prepass?

This bounded investigation checks only the existing two-input promise family.
Build both immutable edge tables using `anchor_witness.py`; choose the first
row whose successor differs and retain the two expected successors. The online
selector may read that one edge, compare, and choose one of the four already
proved schedule classes. It must abstain on an unexpected value. No search for
new anchor orders, new corpus, hardware run, production patch, or copy change.

Decision: PASS for the narrow query certificate only if one queried successor
identifies the promised input, every schedule trace and compulsory/refill ledger
checks, and the paid selector reaches its stated fill result. Otherwise STOP.
Regardless of that result, **UNSEPARATED for a general scheduling policy** until
promise membership, feature learning, complete paid timing and whole-window
Wikidata holdouts are supplied. The certificate does not learn or validate its
promise online. Offline generation and evaluation are charged separately as
trace knowledge, never credited to a production policy.

Model: cold 64-byte lines, 1024 sets, four-way LRU; fixed disjoint edge, one-byte
length, and 16-byte inline arrays. The witness words are twelve bytes, so no
long-word traffic occurs. Charge tags, lane startup, lookahead, failed issue,
refill controls, successful retries, all dispatches, dictionary accesses and
tag restoration. Baseline layout uses dictionary shift zero; only after it,
check 341 and 683 set shifts. No slabs/output/CRC/instructions or physical
latency claims. Those missing costs keep end-to-end policy status UNSEPARATED.

Budget: one two-input certificate, four schedule classes, three fixed layouts,
one standard-library checker and one independent reproduction of the original
witness. At most 30 CPU minutes and 75 elapsed minutes; no timing retries.

## Result: a one-read distinction, not a deployable policy

**PASS for the finite promise certificate; UNSEPARATED for a general policy.**
The first differing row is 15772 (edge line 985). Its successor is 8 in
Together and 49160 in Apart. Read it once, then select stock `0_left` for
Together or `1_then_0` for Apart. The selector requires no interior trace **if
membership in exactly this pair is already guaranteed**. Zero queries cannot
achieve zero edge-fill regret: the original deterministic minimax excess is
2800 fills; randomization still leaves at least 28000/17 expected fills in
one world. Thus the exact promised-family edge-query complexity for zero
regret is one, not a full walk.

This is not a new anchor-order sweep. The checker uses the four schedule
representatives already proved exhaustive for the original edge-only witness.
Dictionary traffic can distinguish other orders within those old classes, so
its `class_oracle` means only the minimum of these four representatives.

| Dictionary set shift | Input | Stock mixed fills | Paid selected fills | Selected compulsory | Selected refills |
|---|---|---:|---:|---:|---:|
| 0 (primary) | Together | 7843 | 7843 | 4245 | 3598 |
| 0 (primary) | Apart | 8449 | 4498 | 4245 | 253 |
| 341 | Together | 8094 | 8094 | 4245 | 3849 |
| 341 | Apart | 7791 | 4809 | 4245 | 564 |
| 683 | Together | 8074 | 8074 | 4245 | 3829 |
| 683 | Apart | 7773 | 4814 | 4245 | 569 |

At fixed layout zero, the paid selected Together ledger is 4196 compulsory
edge, 3500 edge refill, 46 compulsory inline, 98 inline refill, and three
compulsory length fills. Apart has the same compulsory ledger, 245 edge and
eight inline refills. No compulsory lines disappear. This result concerns
refills, not a measured latency improvement.

Every selected replay pays 16 tag-set demands, 16 startup dispatches, 16
lookaheads, 67120 batch dispatches (including reads after a failed batch),
13 failed-issue demands, 16 refill-control demands and 16 tag-restoration
demands. It also pays 134272 dictionary demands and one selector demand.
The edge-event projection exactly equals the existing witness generator,
and all edge-only totals reproduce. Failed issue and refill controls are
not elided; cache refills and lane refilling are separate concepts.

The selector's cold read is a compulsory fill, but moving that already
mandatory line read earlier adds **zero net fills** in these six selected
replays. This is not zero cost: it adds one edge demand, a decision, and a
serial predecessor before schedule-dependent startup. Its dependent-chain
latency, branch/instruction cost and any lost overlap are unmeasured. No
claim of faster elapsed time follows from the unchanged fill count.

## Where the missing knowledge went

The checker constructs both full tables offline, compares 67136 successor
pairs (134272 table reads), retains their exact replies and uses the prior
trace proof to associate replies with schedules. Storing both 32-bit tables
alone costs 537088 bytes; constructing them, obtaining their promise and
learning the schedule association are additional costs. These are supplied
knowledge in the one-query contract, not amortized away by the result.
No Wikidata windows trained or tested this selector. Applying it to Wikidata
would require separately paid feature learning and whole-window holdouts;
matching one of these two replies does not certify membership.

### Added constructive obstruction after the first replay

An exact membership validator is substantially more expensive in the
**arbitrary retained-cycle oracle model**. It gets the same anchors, first
successors, last rows and unordered per-segment sets for free. It must accept
exactly these two complete successor tables and reject every other single
cycle consistent with those observations. On the Together table it must
query at least `m - 4A = 67072` successor rows, hence touch at least 4192
64-byte edge lines when starting cold. These are query/compulsory-read bounds,
not a serial-walk or dependent-chain lower bound: validation can query in
parallel and address order, and dictionary/preparation costs only add work.

Proof: each segment has `n_a - 2` cuttable rows after its anchor and before
its last row. If three cuttable rows `u,v,z` remain unqueried in their path
order, replace their outgoing successors by `f(v),f(z),f(u)`. This exchanges
two internal path intervals. The resulting path has the same start, first
successor, last row and unordered rows, and joining the segments still gives
one cycle. Only those three query replies change. The altered table is not
Together and cannot equal Apart, since the original pair differs at 32 rows.
The validator's entire transcript is unchanged, so it would falsely accept.
Consequently each segment may leave at most two cuttable rows unread; summing
`n_a - 4` gives the bound. The same adversary applies to each accepting path
of an exact randomized validator, with its random bits fixed.

The checker exhausts 330 three-cut choices on path sizes 5 through 12 and
checks a full 67136-row outsider (cuts 1600, 0, 16) accepted by the one-query
selector. The outsider's BWT realizability is **not asserted**. This theorem
does not establish the same bound under the stronger promise of an actual
Open graph derived from valid byte BWT input. It also does not lower-bound
all useful predictors: a heuristic may generalize without validating exact
membership in this pair. Neither the original anchor obstruction nor this
membership bound justifies charging every possible predictor a full trace.

## Reproduce and next action

From repository root, Python 3 with assertions enabled:

```sh
python3 research/synthesis/t116-anchor-query-certificate/check.py > /tmp/query.json
cmp /tmp/query.json research/synthesis/t116-anchor-query-certificate/results.json
python3 docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/anchor_witness.py > /tmp/witness.json
cmp /tmp/witness.json docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/anchor_witness.json
```

Both comparisons passed. `results.json` contains every region/event ledger.
The usable consequence is a boundary on T116 claims: anchor-only impossibility,
full-trace-prepass cost, and exact promise-validation cost are different
statements. A cheap partial observation remains possible in principle; this
receipt supplies no such general policy. Retain UNSEPARATED until an actual
feature acquisition and timing ledger, with whole-window holdouts, exists.
