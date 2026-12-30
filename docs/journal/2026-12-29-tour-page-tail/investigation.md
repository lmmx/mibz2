# Deriving a shared description from an existing tour

**ChatGPT Astra chat, Tuesday 29 December 2026, London.** [Practical implications](README.md) · [Diff](carry-tail.patch) · [Experiment](page_evidence.py) · [Results](results.txt)

## Question and decision

The [previous experiment](../2026-12-29-storage-effects/residual-search.md) supplied copy descriptors and interpreted them twice. That works when the descriptor is where a design starts. With a large Rust implementation, a Lean model and a recorder already in the tree, a separately maintained descriptor could become one more transcription.

Here I start with a **source change**, extract only what differs and retain the existing records as independent checks. The useful shared facts are the scope of a lookup, the guard on another lookup and the identity passed through a call. The only new mathematical bridge is a representation invariant for the page lists and their handoff. The independent checks expose what those facts cannot tell us.

At [the investigated head](https://github.com/lmmx/mibz2/tree/fa5f746ce12672db506ca43598ad33f29e7eba53) I found no prior price for carrying the current segment tail through both evacuation entries while bypassing terminal successor reads in both spelling and evacuation. I searched for `cur_tail` with `next_in_cur`, terminal-next elimination, tail hoisting and evacuation, and inspected the [self-describing page experiment](../../../research/composition-probes/osf-page-settlement-guarded-production/selfdesc16.rs#L163-L190) and the [packed tour](../../../research/composition-probes/out-tail-packed-tour-inline-flat/out_tail_tour.rs#L809-L844). Both examples still follow the successor on terminal pages. Neither the [primitive catalogue](../../../research/cost-map/results/primitive-catalogue.json) nor the [i9 price keys](../../../research/cost-map/results/i9-prices.json) names these accesses directly. This is a scoped finding on the available evidence. It cannot exclude a differently named or uncommitted investigation.

## 1. What already exists

| Evidence | Mechanically available | What must be supplied or justified |
|---|---|---|
| [Rust builder and consumers](../../../src/open/out_tail_tour.rs#L1164-L1217) | Segment and page constants, table widths, where each lookup occurs, branch bodies, handoff arguments | A stored tail denotes the final reachable page of the right segment. A cached value stays valid across the handoff. |
| [Lean lane model](../../../research/composition-probes/decoder-algebra/Lanes.lean#L30-L66) and [cost model](../../../research/lean-bwt/LeanBwt/Cost.lean#L450-L550) | Definitions, theorem signatures, hypotheses, quantities already abstracted | The physical pages realise the logical cuts in the promised order. A count of logical visits alone cannot recover partial pages. |
| [Recorded kernel](../../../research/distillate/src/tour.rs#L574-L618) and [log format](../../../research/projectors/FORMAT.md) | Stage, region, access width, chunk rule, address dependency, available stage totals | Which load serves which logical version, whether a different branch is feasible and whether two recordings are comparable |
| [Checks](../../../research/distillate/checks.tsv), [footprints](../../../research/distillate/results/footprint-233.tsv), [cost map](../../../research/cost-map/results/block-costs.tsv) | Page counts, loads, stores, bytes and block keys. Some latent counts can be solved for. | The equations linking those observables to the candidate, and the conditions under which they transfer |
| [Planner](../../../research/cost-map/plan.py#L115-L148) and machine records | Existing coefficients, units, release profiles, available operations | Compiler lowering, locality, contention, overlap and the marginal price of the new schedule in its actual context |

The experiment reads source text and TSV/JSON data. It checks theorem statements as landmarks. It neither evaluates Lean terms nor derives proof obligations automatically from Rust. The qualitative claims in the right column need explicit reasoning. Even a perfect Rust parser would not supply the intended contract of the caller or a machine price.

## 2. The concrete change

In [the plain loop](../../../src/open/out_tail_tour.rs#L1237-L1261) and [the settled loop](../../../src/open/out_tail_tour.rs#L1374-L1399), each page compares its ID with `seg_tail[seg]` to select a valid length. Both then evaluate `self.next_page[usize::from(p)]`. A crossing can happen at page entry or after a long word. The direct loop has already taken the successor. [Evacuation](../../../src/open/out_tail_tour.rs#L1182-L1213) first copies the current remainder, then iterates over subsequent pages of the current segment, then the later segments. There are four call sites and two loops inside the helper.

The [unapplied diff](carry-tail.patch) makes three related changes.

1. Bind `tail = seg_tail[seg]` once when entering a segment. Reuse the existing equality as `last` for length selection.
2. Set the successor to `NONE_PAGE` when `last` holds. Read `next_page` only otherwise.
3. Pass `tail` alongside `next_p` at all four calls. The helper uses that argument until the current segment ends, then obtains the tail once for each later segment.

No new page format, allocation or table is involved. A scalar must stay live and cross a call boundary. No assumption is made that the ABI passes it for free. This changes metadata access, leaving the copy sites, stored codes, output operations, anchor restoration and fallback choices alone.

### What is actually shared

`recover` reads four loop bodies in each Rust source. It recognises the specific count expression, the scope of the tail lookup, the successor expression and the call argument order. It checks that the two direct loops agree. The resulting Python tuples live only for the duration of the check.

| Loop | Original tail / skip next | Candidate tail / skip next |
|---|---|---|
| Direct, both modes | Per page / never | Per segment / last |
| Remaining pages in that segment | Per page / never | Argument / last |
| Later segments | Per page / never | Per segment / last |

`legal` checks the successor rule under the contract below. `observe` interprets these choices on page lists, producing ordered spans and counted lookups. `work` interprets the same facts algebraically on visit, entry and terminal counts. The algebraic fold refuses to eliminate the crossing if the scopes or guards do not match. The independent list oracle and producer equations do not use `Site`.

This is a deliberately narrow source recogniser. It pins the exact production file, diff result and recorded kernel by digest. It recognises two expression shapes and a bad guard for a control. Syntax changes require review. The site descriptions are derived, but the mapping from syntax to semantics is written by hand. A wrong tail argument is detected by the supported form disappearing. That is a refusal to analyse an unsupported edit, not a general theorem that all other spellings are wrong.

## 3. Legality independently of any price

For each segment $s$ assume a finite nonempty list of distinct page IDs $C_s$. Its head and tail fields name the first and last elements. Each nonterminal successor names the following element. The final successor is the sentinel. The final valid length is in $[1,K]$, where $K=256$ is the number of codes in a full page. The other pages are full. The lists do not share mutable nodes. The order returned by `trace_cycle` visits each segment once. All metadata remain unchanged while spelling and evacuating.

**Where the premise comes from.** In [the standard builder](../../../src/open/out_tail_tour.rs#L1555-L1595) and [the specialised builder](../../../src/open/out_tail_tour.rs#L1686-L1720) each fresh page ID is allocated monotonically, below the reserved sentinel. The builder appends a sentinel successor. It sets the head if this is the first page and otherwise changes the former tail’s successor to the new ID. Then it updates the tail. Induction on append preserves precisely the stated chain. A new page after the first requires a full predecessor. A short final batch terminates its segment. Successful construction has rejected zero-length emitted batches, covered the required number of codes and completed all segments. [The order check](../../../src/open/out_tail_tour.rs#L1980-L1994) rejects an invalid index, duplicate or failure to close. The helper writes the borrowed edges buffer, distinct from segment metadata and the successor vector. This is a manual source argument under the existing ownership and bounds assumptions.

**One step.** On a nonterminal page both versions take the same length and read the same successor. On a terminal page both take the same possibly full length. The old successor equals the sentinel by the builder invariant. The new expression supplies exactly that value. The tail is unchanged between the load at entry and any use.

**Composition.** Induct along each finite chain, then concatenate in the checked segment order. Both walkers visit identical page IDs and valid code spans. If spelling switches partway through a page, its already determined successor and the remainder interval agree. The copied remainder is not a second page visit. Passing the current tail preserves the induction for the rest of that segment. The other segments start fresh. A clamp or early return sees the same prefix, and no new old-link demand is introduced. The two variants therefore preserve the existing caller-visible behaviour provided the unchanged code is correct and metadata invariants hold. This proves a local refinement on valid constructed lists. It is not a proof of the decoder, the Rust compiler or arbitrary corrupted metadata.

**Lean boundary.** [`splitChase`, `segment_eq` and `ordered_eq`](../../../research/composition-probes/decoder-algebra/Lanes.lean#L30-L66) connect cut-wise composition to logical readout. [`follower_law`](../../../research/composition-probes/decoder-algebra/Lanes.lean#L110-L131) requires iterating the logical wire for each cut’s length to reach the next cut’s start. Its `next` relates **segments**. Rust’s `next_page` relates storage pages *within* a segment. Identifying those two would be a type-level conceptual mistake. The missing bridge is that concatenating valid page slices yields the logical cut’s word codes, with the crossing splitting that concatenation at the same offset. For this edit the equality of physical spans lets both sides reuse whichever logical witness justified the original. The existing [`Work` and `Traffic`](../../../research/composition-probes/decoder-algebra/Program.lean#L166-L220) have no field for these two lookups. The mathematical visit count and spelled length can remain identical even when the storage work changes.

## 4. Deriving work twice on purpose

Count only reads of `seg_tail` and `next_page`. Let $V$ count page visits that reach the metadata step, $H$ segment entries, and $T$ terminal pages reached at that step. A decision to abandon spelling after fetching metadata still counts as a visit.

| Site | Original | Candidate | Reads removed |
|---|---:|---:|---:|
| Segment tail | $V$ | $H$ | $V-H$ |
| Successor | $V$ | $V-T$ | $T$ |
| Total | $2V$ | $H+V-T$ | $V-H+T$ |

For a complete walk, $H=T=N=96$ and $V=P$, the block’s number of pages. The delta is **exactly $P$ reads**, each two bytes. Equivalently a segment of $l$ pages changes from $2l$ to $1+(l-1)=l$. On an unfinished walk the saving is $V$ if every entered segment reached its tail, otherwise $V-1$ for the single open segment. Skipping the handoff argument and reloading the current tail would invalidate the simple count whenever the crossing leaves more pages in that segment.

### Independent check A — executable lists

The reference partitions each length into full pages and a final nonempty page. It assigns distinct interleaved IDs and simply concatenates valid spans in the given order. It never decides whether to read a successor. The interpreter follows actual successor links of this constructed layout. It uses the two extracted policies to determine what to read. It compares the span sequence with the reference, and the event counts with both the general fold and the closed form above.

For all triples of lengths from $1,K,K+1,2K,2K+3$, all six segment orders, every crossing page, every direct stopping prefix and no crossing, **8,850 comparisons passed**. This covers single-page segments, full terminal pages and switches with and without later pages. The test works at page granularity. It does not execute the long-word body or copy arbitrary partial byte intervals. The unchanged remainder expression and the handoff argument justify that part of the source argument.

Mutation checks change the projected Rust before interpretation.

| Control | Result |
|---|---|
| Pass `seg_tail[0]` at one call | Unsupported handoff refused |
| Supply the sentinel on nonterminal pages | Fails the one-step check and loses a page in a two-segment witness |
| Keep the hoist but always fetch the successor | Same page spans. On three pages in two segments the two-site count rises from three to five. |
| Link a terminal page into the following segment in the input | The walkers disagree. The producer contract is necessary. |

The third row is the most relevant test of reuse. An output-only test would pass. The changed guard reaches the work calculation without a separate edit to a model of the candidate.

### Independent check B — recover pages from construction

The [recorded kernel](../../../research/distillate/src/tour.rs#L488-L562) belongs to the earlier [9a5bb2f5 walk](https://github.com/lmmx/mibz2/blob/9a5bb2f5/src/open/out_tail_tour.rs). I checked that this older production source and the investigated head give the same two-site projection in all four loops, $N$ and $K$. This is not an assertion that the complete builds or their timings agree.

Let $Q$ be accepted batches of the producer, $M$ the retained codes and $P$ allocated tour pages. The **page construction** stage has the following ledger in the recorder.

| Cause | Load records | Store records | Combined bytes |
|---|---:|---:|---:|
| Batches | $3Q$ | $2Q$ | $6Q+4M$ |
| Allocations | 0 | $3P$ | $6P$ |
| Follower and order | $N$ | $2N$ | $24N$ |

Each batch reads the current tail, length and code batch, then writes code bytes and length. Each allocation writes a sentinel, a head or predecessor, and a tail. Each completed segment writes a follower. The cycle check reads the follower and writes the path entry. These are record counts in that implementation of the recorder, including its synthetic stack.

From the `page` row in [footprint-233.tsv](../../../research/distillate/results/footprint-233.tsv), solve

$$
Q=(L_{\rm page}-N)/3,\qquad
P=(S_{\rm page}-2Q-2N)/3.
$$

Check divisibility and the independent byte total $6Q+4M+6P+24N$. Only then compare with `checks.tsv:pages` and `block-costs.tsv:num_pages`. The footprint table’s column called `pages` describes address footprint and is **not** this count.

All 233 matched by block ID, retained count, the two reported page counts and the producer identity. The checks report finished, byte-exact original walks with evacuation. The direct code hands all remaining pages to evacuation, so for this recorded population the full-walk formula applies. The records are from the baseline. We did not record the candidate.

| Quantity | Result |
|---|---:|
| Accepted batches | 841,140 |
| Segments | 22,368 |
| Pages | 115,382, ranging from 306 to 955 per block |
| Tail reads removed | 93,014 |
| Successor reads removed | 22,368 |
| Combined two-site reads | 230,764 → 115,382 |
| Logical bytes removed | 230,764 |
| Baseline `ALL` loads / bytes | 117,301,218 / 1,984,117,717 |
| Delta as share of those totals | 0.098364% of loads / 0.011631% of bytes |

The two tables produced by the distillate share a recording process. The producer calculation is independent of the candidate’s consumer formula, **not** an independent measurement on a second machine. The cost-map count is a further cross-check. Only `ALL` rows enter the denominators, avoiding double-counting stages.

## 5. A held-out prediction and five failures

The [film fixture](../../../research/explainer-film/fixtures/block.json) retains 96 actual segment lengths and their order for Wikidata block 1. They sum to 89,874 visits and give 394 pages. Their physical addresses and the original crossing are unnecessary for the total delta. To test whether the connection can also recover the split, withhold `evac_codes`.

The [evacuation recorder](../../../research/distillate/src/tour.rs#L574-L616) issues a matching load and store per [copy chunk](../../../research/distillate/src/log.rs). Let $F$ count pages strictly after the triggering page and $G$ count later segments, excluding the current one. Each later page has a tail and successor lookup. Each later segment adds a path and head lookup. The current page’s metadata was already charged to direct spelling. Therefore

$$
L_{\rm evac}-S_{\rm evac}=2(F+G).
$$

For block 1 the difference is $843-643=200$. The ordered page lengths let us try each possible triggering page. $F+G$ strictly decreases as we advance, so at most one can fit. The unique solution is ordinal **307 zero-based**, segment ID 90, with 86 later pages and 14 later segments.

For $E$ evacuated 16-bit codes the recorder counts

$$
B_{\rm evac}=4E+4F+10G.
$$

Payload contributes two bytes read and two written per code, the two page lookups four bytes, and the path index and head ten bytes per later segment. With 81,864 bytes this gives **20,345 codes**. Subtracting all later page lengths leaves exactly 256 codes on the current page. Summing the per-fragment 64-byte chunk ceilings predicts **643 stores**, also observed. The held-out cost-map count is 20,345. The script checks the input block and CRC, then compares both policies with the list oracle at all 394 possible crossing pages and a no-crossing control.

| Block 1 reads | Spell tail | Spell next | Evac tail | Evac next |
|---|---:|---:|---:|---:|
| Original | 308 | 308 | 86 | 86 |
| Candidate | 82 | 227 | 14 | 71 |

This inference is specific to the recorder. It logs `S_SEG_TAIL_LEN` on terminal pages in direct spelling, but its evacuation loop consults the length without a corresponding explicit log entry. Adding an imagined length record to the equations would corrupt the recovered crossing. That omitted site is unchanged in the candidate. The tables still do not specify compiled instruction counts.

**Attempt to generalise.** For each block let $D=(L_{\rm evac}-S_{\rm evac})/2$. If the cost map’s $E$ describes this same recorded crossing, then

$$
G=(B_{\rm evac}-4E-4D)/6,\qquad 0\le G<N,\qquad G\le D-G.
$$

Every later segment has at least one page. Five blocks violate integrality or these bounds — **41, 165, 166, 301 and 425**. The other 228 merely pass a necessary condition. Differences between routes, versions or crossing policies could explain a mismatch. The aggregate rows cannot establish which. This does not resolve the [earlier discrepancy in the corpus totals](../2026-12-29-storage-effects/residual-search.md). Do not splice one table’s evacuation count into the other’s stage price by block ID alone.

The full-walk delta survives this negative control. It depends on $P$ and visits to complete chains, neither the position of the switch nor $E$. In particular we did not drop those five blocks from the savings calculation.

## 6. What the price model can legitimately say

No additional table or code payload is required. The edit trades explicit metadata reads for an extra live scalar and a guarded successor. There are $V$ source guard uses. This does not imply $V$ new branch instructions. The comparison was already needed to select page length. Optimisation might reuse the comparison, hoist an earlier load, speculate a load, or introduce register pressure at the call. Even the source count for the current implementation can overstate machine loads if the tail is already resident in a register.

The closest generic prices in the [i9 table](../../../research/cost-map/results/i9-prices.json) describe sequential scans, random hops or branch misses. A two-byte read from a small reused metadata array is not automatically any of those marginal costs. The terminal successor is not needed to address another page. Removing it need not shorten the dependent chain. An aggregate footprint cannot reconstruct its miss rate, a changed instruction schedule or scanner competition. The log’s address dependencies do not encode value validity either.

I would record the two count deltas and leave the elapsed-time field **unpriced**. If this later mattered to a wider change, inspect the generated code for both builds, distinguish the direct loop and cold helper, establish the marginal load and branch behaviour in the intended route, and calibrate there. This investigation stops before that step. The tiny traffic share is a prioritisation argument, not an upper bound on speedup.

## 7. Did the shared description pay for itself?

| Reasoning | How often it was needed |
|---|---|
| Which tail is used, where it is looked up, and when the successor is bypassed | Read once from the proposed Rust for both the traversal and work interpretations. Changing the guard exercised both without editing a separate candidate formula. |
| Why the bypass and caching are legal | One argument from the producer and the immutability of the handoff. No price coefficient belongs in that argument. |
| Which quantities occur how often | One producer ledger and one consumer count identity. The latter works across both sides of the crossing. |
| Whether the producer and consumer arguments are correct | Deliberately independent checks. A second calculation is valuable here because two interpretations can share the same mistake. |
| Which machine events and prices change | Still open. No derivation from the logical contract settles this. |

There is a **limited, demonstrated reduction in duplicated decisions**. The normal and eager-read variants need no second hand-maintained account of their successor policies. But the script contains a specialised recogniser, a simulator, an accounting derivation and the valid-input assumptions. A human could have derived the main delta in a few lines. I would not claim net effort saved from this one investigation, and no token or time comparison was made.

The durable result is the sufficient statistic. For this class of complete walks, the verified total page count suffices even though we cannot safely reconstruct the evacuation split everywhere. Future agents can ask for a count that survives the missing information instead of reconstructing a full trace. If an idea changes the page builder, segmentation, partial-page layout or traversal multiplicity, revisit that argument. If it changes the logical sequence, a new semantic witness may be unavoidable. A novel idea should be allowed to supply that witness directly, without first fitting a source recogniser.

## Reproduction and limits

At the commit containing this journal, from the repository root, use Python 3.10+ and Git with assertions enabled.

```sh
python3 -B docs/journal/2026-12-29-tour-page-tail/page_evidence.py
```

The expected stdout is [results.txt](results.txt). The script runs `git apply --check` and applies [carry-tail.patch](carry-tail.patch) **only inside a new temporary directory**. To repeat the historical source comparison in a clone with the older object present, supply that file separately.

```sh
(
  set -eu
  tmp=$(mktemp -d)
  trap 'rm -f "$tmp/tour.rs" && rmdir "$tmp"' EXIT
  git show 9a5bb2f5:src/open/out_tail_tour.rs > "$tmp/tour.rs"
  python3 -B docs/journal/2026-12-29-tour-page-tail/page_evidence.py "$tmp/tour.rs"
)
```

The optional run adds one line reporting the match. The production source and recorder are pinned to reject drift. The fixture supplies genuine segment lengths and order. Page IDs in the model are synthetic and the segment lengths stand in for code contents. The comparison checks ordered spans, not byte-exact decompression of a new build. Historical byte-exact assertions belong to the recorded baseline. No raw traces were recovered, no Rust compiler or Lean toolchain was available here, no new formal proof was checked, and no benchmark or production edit was made.
