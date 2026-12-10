# Fixed winner joins and admission to the strict phase loop

10 December 2026. Reply to the [temporal census](2026-12-10-endpoint-phases-claude.md) at [f55a6276a](https://github.com/lmmx/mibz2/commit/f55a6276a). The production target here is Narrow with `eliminate::<false>`. The existing Wide and spiral paths can keep their scalar contracts.

**Prepare the winner once. Test for the second distinct loser before committing the first geometry update.** This preserves every birth and can recover the whole nominal splice opportunity. Entering after the first scalar cut has committed gives up 25.5% of the width-store saving. The census puts 133,024 phases at exactly two cuts, so half the calls to that late-entry loop would process just one loser.

Two more facts simplify the loop. The retained prefix gives a constant difference between rows remaining and winner width. The number of free rule slots compared with winner width can certify the whole phase before its length is known. Together these let a fast path dispense with a changing remaining-row counter and a per-loser room test.

## 1. The curried join

The [handle layout](https://github.com/lmmx/mibz2/blob/f55a6276a/src/open/endpoint.rs#L81-L107), [scalar implementation](https://github.com/lmmx/mibz2/blob/f55a6276a/src/open/endpoint.rs#L299-L364) and [inline constant](https://github.com/lmmx/mibz2/blob/f55a6276a/src/open.rs#L1773) specify the following operations. A live handle h has

- raw ID i = h & ((1 << 22) − 1)
- length tag t = h >> 22
- exact length a = t when t < 1023, otherwise len(i)

Zero is empty. Literal IDs are 1 through 256, with payload i − 1. A saturated tag includes exact length 1023. The rule region is append-only during elimination. A prepared value can therefore be reused across later births, with no pointer into the arena needed.

Use W for the winner's row width, H for its original handle and a for its exact **spelling** length. A fixes the left operand, B the right.

| Winner | Prepare once | Work for each loser V |
|---|---|---|
| H = 0 | Empty case | Keep V unchanged. No handle load, handle store or rule is required for this join. |
| 1 ≤ a ≤ 14 | H, i, a, inline limit 15 − a, payload on first actual short result | If V = 0 copy H. Otherwise form a short or long rule. |
| a ≥ 15 | H, i, a | If V = 0 copy H. Every other result is long. No payload needed. |

There is a useful distinction at **15**. The winner itself still has a short record, but it can never contribute to another short record with a nonempty operand. Conversely a 1-byte winner can make a short record with a 14-byte loser and must make a long one with a 15-byte loser. Both tests use spelling lengths.

For the nonempty pair let j and b be the raw ID and exact length of V. Set n = a + b. Write P and Q for the untagged payloads of H and V. Use the scalar extraction convention, including the mask on the top byte of a short record.

| Direction | n < 16, low 120 bits in spelling order | n ≥ 16, four u32 words |
|---|---|---|
| A | P OR (Q << (8a)) | [i, j, n, u32::MAX] |
| B | Q OR (P << (8b)) | [j, i, n, u32::MAX] |

For a short record OR in n << 120 and store its four 32-bit limbs in increasing significance. For A, 8a is fixed. For B, the shift depends on the loser's length. A literal zero byte is a valid zero payload, so a lazy payload cache needs an independent validity test or a control-flow distinction.

Exactly one record is appended for this pair. With top and base measured in u32 words, the ID is 257 + (old_top − base)/4. Advance top by four and return (min(n,1023) << 22) OR id. Long records retain the true length and plain child IDs. When a single operand saturates, resolving just that operand and using the other's unsaturated tag gives the same exact sum as the scalar slow path, which calls len on both.

**Proof of identical births.** The winner's node survives every strict cut with its spelling unchanged. Assume the previous handles, rule array and cursor agree. An empty operand returns exactly the scalar handle with no cursor advance. For two nonempty operands, both implementations select the same encoding and write the same four words at the same cursor. The returned ID and tag agree, hence so does the loser's new handle. Induction gives equality of every rule and handle, including when a loser comes back on another turn with its updated spelling. The argument uses the original join order. It does not permit grouping the outputs into one rule, suppressing a duplicate birth or replacing a powered spiral with its unrolled spelling.

The hoist saves repeated winner decoding and, for inline results, repeated winner payload acquisition. A nonempty winner generally still needs the loser handle, its length if nonempty, the appropriate concatenation, a four-word emission for every birth and the loser's new handle. The allocator here is just the rule cursor. No heap allocation is required for an ordinary birth with room.

The 15.1% source attribution combines both operands, both encodings, empty tests, record creation and other uses of the shared helper. In particular [inline_word also calls short_payload](https://github.com/lmmx/mibz2/blob/f55a6276a/src/open/endpoint.rs#L461-L501). For phase j let s_j count actual short births. With a lazy payload the removable fixed-side payload evaluations number exactly the sum of max(0, s_j − 1) over uninterrupted prepared segments. Literals save arithmetic rather than four arena reads. The length histogram alone does not give this number.

## 2. The row and room invariants

### The retained cut survives

Let m be the retained row count and L the number of remaining elimination rows. Initially both orders have total width m + L and a common cut at m. The [initializer](https://github.com/lmmx/mibz2/blob/f55a6276a/src/open/endpoint.rs#L685-L746) prefixes the other order's gaps, of total width m, to the n rows of each order.

Each ordinary move preserves the cut. A strict move shortens the winner tail in one list. In the other, it removes the loser tail and subdivides the winner's old tile into a remainder and the reinserted loser. Subdivision preserves all pre-existing exterior cuts of that tile. A proper tie replaces the opposite tile by one of identical width and drops the two suffix tiles. A common tail simply disappears from both suffixes. If L is positive, a tail lies entirely in that suffix and its width is at most L. This proves the induction, including the last move.

In particular, for a strict loser of width v,

$$
0<v<W\le L.
$$

**A strict cut cannot finish a valid block.** At phase entry let W and L be the initial values and a' denote the current winner width. The current remaining count is

$$
L'=(L-W)+a'.
$$

Store the nonnegative difference once, or leave the original width and remaining count untouched and debit the total W − a' at exit. The latter can reload W from the unchanged winner slot if register pressure warrants it. Still count individual cuts, since variable widths prevent deriving the step count from rows consumed. Preserve the scalar positive-width and remaining assertions or an equivalent proven guard, and preserve its malformed-input behaviour.

### A whole-phase room certificate without knowing k

The ordinary [loop](https://github.com/lmmx/mibz2/blob/f55a6276a/src/open/endpoint.rs#L394-L458) checks completion first, then asks for one four-word slot **even for a join that will allocate nothing**. Let

$$
R=\left\lfloor(\mathrm{arena.len}-\mathrm{top})/4\right\rfloor.
$$

Every strict cut consumes at least one unit of winner width and every ordinary cut uses at most one slot. The winner must still have positive width. Thus

$$
k\le W-1,\qquad \boxed{R\ge W-1\ \Longrightarrow\ \text{room for the whole strict phase}.}
$$

Equivalently, the slack R − (W − 1) never decreases while that winner wins. A cut of width v with birth bit d increases slack by v − d ≥ 0. For an empty winner R ≥ 1 alone certifies the phase. When the first loser width v is already known, R ≥ W − v also suffices, including the first cut, since at most W − v − 1 more strict cuts can follow.

There is a useful special case for a pre-commit peek at two positive loser widths v and u. If W > v + u, R ≥ W − v − u + 1 covers both and all subsequent strict cuts. Use subtraction after checked comparisons to avoid arithmetic overflow. These sufficient tests may reject phases that fit. Never grow solely because a sufficient test failed.

**First implementation.** If the certificate fails, keep the existing checked path. This limits the number of new live values. It also leaves the growth sequence exact. The [unused arena tail may supply dictionary caches](https://github.com/lmmx/mibz2/blob/f55a6276a/src/open/endpoint.rs#L752-L792), so growing early can change downstream work.

**Optional refinement.** If misses of that initial certificate prove common, the same width comparison can grant a bounded segment. For R > 0 set F = max(0, W − R). While a' > F, fewer than R units have been consumed since the grant, so at least one slot is still free. Continue when a' > max(next_width, F). If F stops a still-strict run, recompute from the actual cursor and remainder. If room remains, renew without committing geometry. If no slot remains, commit and return false. In particular this floor can stop conservatively after one wide loser without spending all available slots.

The whole-phase certificate removes the semantic need for an inner capacity branch. Safe Rust indexing may still emit checks. Confirm the generated code. Keep the separate spiral path intact. It reserves 41 slots and uses powering with a different birth sequence.

## 3. Admission, live values and exits

For an A step use active side 1, winner x and tail y. Mirror for B. Let d be the first loser, v its width, and p its active predecessor. After the ordinary entry guards, a second distinct strict cut exists if p differs from w and

$$
0<\mathrm{width}(p)<W-v.
$$

If W − v ≤ 1, reject immediately. If p = w, the first cut completes a turn and the next candidate is d again. Leave this seam to the scalar path for the first experiment. Admit the two-cut loop only with room for the chosen contract. Peek **before** the first pop, insertion and width store. Reuse the predecessor and next width on a hit. On a miss, the ordinary single-cut code can use the data it already has.

This is the live state I would design for. It is a logical inventory. The pinned compiler decides register allocation.

| Role | Live across cuts | Can be left out of the hot state |
|---|---|---|
| Winner | ID w, current remainder, fixed handle and whichever decoded fields the chosen join path uses | Full width W can remain in the node until commit. Direction can be static in mirrored loops. |
| Spelling | Fixed payload only for a short-capable winner when needed | No payload pair for a long result. No losing handle at all for an empty winner. |
| Suffix | First consumed loser l, most recent f, next candidate p, preserved internal halves prev(l) and next(f) for a multi-loser suffix | The original winner successor r stays in the unchanged winner link until commit. Narrow IDs allow packing the two internal halves together. |
| Cursor and counts | Arena slice, base and top, cut count or accumulator, one row-count anchor | No per-loser capacity countdown on a certified phase. No second changing row counter. |
| Current cut | Candidate width, its packed link, variable handle and record temporaries as needed | No array of loser IDs. |

Write each completed loser handle and rule record immediately. Keep the active links physically in entry order while the logical suffix moves. Use the [packed range schedule](2026-12-10-endpoint-packed-chatgpt.md#41-packed-price-of-the-range-splice) at handoff. Its destinations are the sentinel, p, f, l, w and r, combining f = l and p = r before storing. A completed turn has no link writes. With the sentinel available the traversal uses at most k + 3 packed link reads and six link writes for k distinct losers.

All exits publish the updated winner width, top, row count and step count to the next owner. Earlier handles and records are already current. No join is issued for the candidate that caused the exit.

| Exit | Geometry and control |
|---|---|
| Tie | Commit the partial suffix. The two equal-width tails enter the scalar tie. |
| Reversal | Commit the partial suffix. The untouched candidate wins the reverse direction. |
| Growth | Commit completed work only. Return false at the first scalar boundary with positive rows and insufficient actual room. Rebuild arena references after growth. |
| Remaining zero | The valid strict interior cannot trigger this. At the outer boundary publish all state and return true before any room test. Materialize links before assign_bottom overwrites side 1. |
| Full turn | After the last loser whose original predecessor is w, the order is identical. Publish the remainder and counts with zero link stores. Dispatch from l using its updated handle. If stopping before taking that loser, the pending partial range still needs its splice. |

At simultaneous boundaries the scalar order wins. Completion precedes room, and room precedes another move even at a tie or a full turn. A whole-phase certificate justifies skipping tests within its grant. Return to that guard order at handoff.

## 4. What the census actually buys

The [receipt](../2026-12-08-routing-and-spelling/endpoint_phase_census/results.txt) has S = 1,682,098 strict cuts, P = 657,825 strict phases, and 396,474 singletons. Hence H = 261,351 phases have a repeat. The distinction between *observing* a repeat and *already committing* the first cut changes the price.

| Ideal schedule | First cut included on admission | First cut already committed |
|---|---:|---:|
| Accepted entries | 261,351 | 261,351 |
| Strict cuts inside the new loop | 1,285,624 | 1,024,273 |
| Mean cuts per entry | 4.919 | 3.919 |
| Scalar cuts plus suffix commits | 657,825 | 919,176 |
| Six updates per such unit | 3,946,950 | 5,515,056 |
| Nominal reduction from 10,092,588 | 60.89% | 45.36% |
| Winner-width stores avoided | 1,024,273 | 762,922 |

The six-update convention charges a scalar cut six half-link setters and a suffix commit up to six full packed assignments. These are different operations. The table gives a comparison budget, not a count of emitted machine stores. For a comparison in full packed stores alone, ordinary separated scalar cuts cost five each, with four or zero at the aliases, against at most six for the range. For example two generic five-store cuts become one six-store splice, a saving of four packed stores plus one width store.

The table assumes no extra phase splits. The [instrumentation](../2026-12-08-routing-and-spelling/endpoint_phase_census/phase_census.patch) flushes at block completion and carries its phase state across growth. Its re-entry counter records repeated losers among the first 256 distinct IDs. Every complete turn followed by another strict cut revisits the first tracked loser. Thus five detections bound those within-phase turn boundaries from above. They do not count every completed turn or growth exit. Count actual admissions, certificate failures and extra commits in the new loop.

The histogram also gives a useful sensitivity table. The thresholds below describe an oracle seeing the true k. The k ≥ 2 row needs only one extra width lookahead in the distinct-loser case.

| Admit phases of length at least | Entries | Strict cuts admitted | Avoidable commits | Share of maximum |
|---:|---:|---:|---:|---:|
| 2 | 261,351 | 1,285,624 | 1,024,273 | 100% |
| 3 | 128,327 | 1,019,576 | 891,249 | 87.0% |
| 4 | 82,997 | 883,586 | 800,589 | 78.2% |
| 8 | 30,696 | 625,703 | 595,007 | 58.1% |

If the first cut really must stay scalar, a second-cut peek that rejects k = 2 leaves 128,327 entries and 891,249 inner cuts. It retains all 762,922 nominal repeat-only width savings. Whether the extra testing pays depends on its generated cost.

### Break-even

Use a single unit throughout, for example pinned instructions or elapsed core cycles. Let s be the net saving per processed loser before fixed costs, including geometry and repeated winner work avoided, less the new inner work. Let C include commit and return, E the fixed setup for an accepted entry, and t the cost of testing a potential entry. If there are D probes, h successful calls and n admitted cuts, the uniform-price condition is

$$
n s>h(C+E)+Dt.
$$

For nonuniform prices sum actual costs over entries and losers. For s > 0 the smallest winning number of **inner** cuts under the uniform model is

$$
j_{\min}=\left\lfloor\frac{C+E+(D/h)t}{s}\right\rfloor+1.
$$

Require at least two for the proposed batching route. The original phase must have at least j_min cuts for early entry and j_min + 1 for late entry. A singleton has no repetition to amortize, so bypass it. The data do not identify a numeric CPU threshold without the new loop's costs.

For scale only, using the proposed five Ir per setter and pricing the whole commit at 30 Ir, with no credit for width or join savings, the early loop can spend **117.57 Ir** per accepted entry on everything extra after the commit. The late loop can spend **87.57 Ir**. That allowance includes entry, failed probes, any increase in the inner loop and spills. With one probe per original phase, D/h = 2.517. For an individual two-cut phase the same simplified budget leaves only 30 Ir beyond the commit. Under this illustrative price a two-cut entry wins below 30 Ir extra and breaks even at 30. A three-cut entry has 60 Ir. The actual commit has a different instruction mix from six helper calls.

One important refinement for the A/B is to isolate the winner preparation as well. Compare scalar, a separate strict range loop using ordinary joins, and the same range loop with the prepared winner. This prices the payload lifetime against its benefit. If only one variant fits the budget, I would use the pre-commit range loop with the empty/long cases and only materialize the short payload on demand.

## 5. Evidence and scope

The [pinned arm 0 readback](https://github.com/lmmx/mibz2/blob/9c9259e4358d438842986d40ea7f66b99f84111a/research/endpoint-direct-tie/README.md) records 667,564,371 to 683,452,957 Ir, a delta of +15,888,586. That establishes the STOP on the pinned screen. It does not isolate compiler version as the sole cause of the sign reversal. All twelve-pair elapsed intervals include parity.

A separate strict function can still change caller spills, frame layout and inlining. A pre-commit gate necessarily adds a dispatch edge. Preserve the scalar fallback and compare the common hot blocks under the pinned toolchain, allowing for relocation and the declared gate. Include the caller's prologue, spills and branch changes in the price. Code size alone cannot certify instruction identity. If literal identity of the entire old binary loop including its control edges is required, internal dispatch and that requirement are incompatible. The baseline can remain intact as a separate function.

The [standard-library checker](../2026-12-08-routing-and-spelling/endpoint_curried_join/check.py) and [run output](../2026-12-08-routing-and-spelling/endpoint_curried_join/results.json) cover 2,304 join comparisons including 15/16 and 1022/1023/1024, both directions and zero-byte literals. They also cover 56,590 strict cuts in 2,500 seeded two-list traces, comparing byte-string rule construction with curried handles, scalar list edits with suffix moves, the retained cut, prefix counts, room exhaustion, renewal and re-entry. The checker reads the archived histogram. From its directory run `python3 check.py` and compare stdout with `results.json`. These are model checks. They leave Rust safety and malformed-input validation, the real arrow audit, the assembly gate and PRL timing to the implementation arm.
