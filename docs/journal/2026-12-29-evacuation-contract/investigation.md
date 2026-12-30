# A minimal contract for the first evacuation

**ChatGPT Astra chat, Tuesday 29 December 2026, London.** [Practical implications](README.md) · [Source](contract.py) · [Ledger](predictions.tsv) · [Run output](results.txt)

## 1. Minimal for which question?

The [earlier reconciliation](../2026-12-29-evacuation-census/README.md) identified three distinct observations of the same tour. An organisation that produces a scalar called `evac_codes` has forgotten how that scalar was obtained. There are three different tasks here.

| Question | Sufficient information under the fixed tour assumptions |
|---|---|
| Can I use this count in a model expecting a particular definition? | An input key, a versioned quantity and its policy. |
| Where did this run first evacuate? | The first failing checkpoint and its first unread code index. With $M$ total codes and first unread index $u$, the count is $M-u$. |
| What would happen if a different cursor reached the same page? | A function from incoming room to first crossing. Its irreducible breakpoints are derived below. A whole walk additionally needs a cursor transition between pages. |

The three aggregate totals alone cannot identify a mechanism. Arbitrarily many classifiers can reproduce three numbers. I used the source guards and previous per-block evidence to construct a small hypothesis, then tested what could be removed. The results are relative to the present logical code order, valid nonempty words, fixed page layout and successful walks. There is no universal lower bound on a representation of decompression in this argument.

## 2. Prevent the category error at the join

Hold fixed the corpus and block, the reconstructed Open tour, 96 segments, up to 256 packed 16-bit codes per page, the static reserved boundary, 16-byte inline allowance, strict greater-than check and unit of unread codes. The contract counts the suffix beginning at the first unread code. There is no rounding of the count to a whole page or machine word.

| Policy | Eligible checkpoints | Position used | Sum |
|---|---|---|---:|
| Page | Page entry | Raw spelled bytes | 8,139,476 |
| Plain | Entry and after a long word | Raw spelled bytes | 8,143,545 |
| Settled | Entry and after a long word | Spelled bytes plus the signed change committed by RLE1 settlement | 8,143,013 |

The [static census](../../../research/composition-probes/width-stratified-swar-osf-spell/stage0_census.py#L561-L582) illustrates Page. [The plain speller](../../../src/open/out_tail_tour.rs#L1237-L1342) illustrates Plain. The [settled recorder](../../../research/distillate/src/tour.rs#L718-L775) illustrates Settled. The published [spelling study](../2026-12-19-hot-loop-chain-spelling.md#L34-L46) has the Page total, but its [T0 loop](../../../research/explorations/hot-loop-chain-spelling/spell-screen/src/main.rs#L1227-L1295) contains both tests. The editorial origin of the reported total remains unproved. This is a reason to label the procedure that produced a number independently of the implementation being discussed.

**Lower bound on policy distinctions.** Two policies can share a label only if they are substitutable for the requested observation on every allowed input. Block 381 distinguishes Page from both other policies. Block 166 distinguishes Settled from both others. Therefore at least three classes are needed on this very corpus. A three-valued policy identifier suffices. The two decisions can be encoded in one field. The observed policies do not span a full two-by-two experiment.

**API tested.** The experiment’s `Key` contains corpus digest, block ID, schema and policy. The versioned schema fixes the constants, unit, boundary convention and semantics documented here. `Policy` supplies the two decisions to the calculation. `Count` carries the result and key together. `for_pricing` takes an expected key and permits exact substitution only when it agrees. This is a prototype compatibility gate. The existing planner is unchanged.

The gate accepted 699 correctly keyed uses and refused one attempted substitution for every unordered pair of historical policies on every block. Out of those 699 attempts, 649 would have looked fine to a numerical equality check. The other 50 comprise 20 Page/Plain, 5 Plain/Settled and 25 Page/Settled differences. The test also rejects a bare integer, wrong block, wrong corpus, unknown schema and the diagnostic policy below. Deliberate contrasts operate on the labelled results without calling the substitution gate.

The producer should attach the key. A consumer cannot reliably recover it from a value. A dishonest or mistaken producer can still attach a wrong label. Preserve source revision, route and evidence kind for audit. For arbitrary new designs the input identity must also pin the tour and layout, or a proof of equivalent inputs. In this experiment a single reconstruction under the pinned schema fixes both. For aggregates, check the policy *before* summation and preserve the block population and multiplicities. If a safe comparison across definitions exists, require an explicit conversion or an equivalence argument.

## 3. Deriving the decision from the geometry

Within one page let $c$ be its actual number of valid codes, $u$ its first code index in the full walk and $w_i$ the byte length of word $i$ (one-based within the page). Let $D$ be the number of raw bytes spelled before this page and $\delta$ the signed change from settlement already committed. Define the boundary $B=n-512P$ for $P$ pages and $n$ raw bytes. Let $I=16$.

The only incoming quantity used by the local tests is **remaining room in bytes**

$$
s=B-D-\delta-Ic.
$$

At entry evacuate if $s<0$. Otherwise consider the first $j$ words. The next test compares the actual output end plus the remaining allowance to the same boundary.

$$
D+\delta+\sum_{i=1}^{j} w_i+I(c-j)>B
\quad\Longleftrightarrow\quad
x_j=\sum_{i=1}^{j}(w_i-I)>s.
$$

For Page stop after the entry test. For Plain use $\delta=0$. For Settled use the actual committed displacement at this page. Once a test fires the output quantity is **$M-u-j$**, taking $j=0$ for an entry hit. The triggering long word has already been consumed from the code stream. Ending at exactly the boundary is allowed.

An increase in $x_j$ requires $w_j>I$. The first strict exceedance after a successful entry must therefore be at a long word. Testing every prefix and discarding non-increases yields exactly the same first crossing as the Rust long-word guard under these assumptions. No separate list of all long-word identities is required for this question.

### What can be thrown away?

Start with the record height zero. Keep $(j,x_j)$ only when $x_j$ exceeds every earlier height including zero. For a nonnegative $s$, the first retained height strictly above $s$ supplies the answer. If none exists, the page succeeds. Entry failure, a crossing after the final code, and a successful page are distinguishable outcomes. The implementation stores pairs in height-first order.

**Sufficiency.** A discarded prefix has some earlier prefix at least as high, or is nonpositive. It cannot be the first prefix strictly above any nonnegative $s$.

**Necessity for arbitrary integer room.** For any retained record, choose $s$ equal to the previous record height, or zero for the first. All earlier prefixes pass and this record fails. Removing it changes the first failing position or changes a failure to success. Conversely, the first-hit function identifies each retained position and the interval of integer budgets for which it wins. If the height is $h$, the largest budget in that interval is $h-1$. So one can recover the list from the function. It is a canonical representation of the observable behaviour, up to encoding.

This does not prove a minimum byte count. It also does not say that every record is necessary for the one or two incoming positions actually seen on a particular page. With a known budget, a streaming check can stop at the first hit. With just three fixed queries, caching their answers may be cheaper.

### Composition within a page

Open fragments need the length $l$, the final excess $d$ and the record list $R$. To concatenate fragments $a,b$, add their lengths and final excesses. Keep $R_a$. Shift every record of $b$ by $l_a$ positions and $d_a$ bytes and append just those whose shifted height exceeds the previous maximum of $a$ (including zero). Discarded records of $b$ remain dominated after the shift. This is associative because it computes the same summary as concatenating the original word lists. The empty list supplies the identity.

The final excess cannot generally be inferred from the records. Width lists [16] and [15] both have no positive records. Append [17] at zero room. Only the first concatenation crosses. Length is needed to locate a hit in the right fragment if the offset is not supplied elsewhere. For instance [16] and [16,16] both have zero excess and no records but place the next crossing at different indices.

This law is deliberately restricted to fragments of a **single page**. A new page resets the allowance using its own valid length. Settlement can intervene there. Merging across that boundary without a transition is unsound.

## 4. The cursor is a separate input to the page decision

Knowing $s$ is sufficient locally. Obtaining the next $s$ can be harder. Two equal-length byte strings can produce different RLE1 changes. For example, five distinct bytes and four equal bytes followed by a zero have equal raw length, while the latter contracts by one when committed. Word-length profiles alone lose that distinction.

`committed_shifts` scans the reconstructed raw stream for complete RLE1 groups. Each contributes its count byte minus one. It advances through those groups in page order, respecting the [8 KiB trigger, seam carry and temporary expansion limit](../../../research/distillate/src/tour.rs#L299-L420). It tracks the uncommitted start, the run index and signed shift. For a possible commit it also needs the **maximum partial expansion** as well as the net change. It defers the commit if the temporary space would cross the reserved boundary.

A producer that already observes the effective output cursor can supply that value at each page instead. The signed displacement is a sufficient input at the decision boundary. It is not a complete state for simulating a new settlement schedule. Neither the final block-length difference nor a nonnegative-only displacement is adequate on this corpus.

The experiment’s fourth combination, **Shadow**, holds the settled cursor rule but suppresses the post-long check. It uses an out-of-place calculation and never writes into a live buffer. It is a diagnostic counterfactual only. Continuing a physical in-place speller after ignoring a necessary crossing can destroy unread data. The simulation does not certify that such an execution is legal.

## 5. Test against all 233 Open blocks

I used the inputs at [73525af](https://github.com/lmmx/mibz2/tree/73525af9a8ec7082de7051c49ee2e077d49b554d). [contract.py](contract.py) reuses the [previous replay](../2026-12-29-evacuation-census/replay.py) for the pinned corpus, CRC-checked blocks, raw RLE1 bytes, word ends, page order, constants, run recognition and the projection into EVAC records. It implements the cursor scan and first-hit calculation separately. It never calls the old crossing function. The reference counts are consulted after prediction. Only a deliberately lossy control uses the final output length.

| Check | Result |
|---|---:|
| Counts and crossing page ordinals against the [previous ledger](../2026-12-29-evacuation-census/blocks.tsv) | 699/699 |
| Plain counts against the [cost map](../../../research/cost-map/results/block-costs.tsv) | 233/233 |
| Settled projection against the [logged EVAC loads, stores and bytes](../../../research/distillate/results/footprint-233.tsv) | 233/233 triples |
| Two half-page summaries composed versus direct page summary | 115,382/115,382 |

The Page column is a reconstruction. The spelling article does not supply 233 independently observed Page counts. The shared reconstruction and logging projection could carry common errors. The EVAC comparison checks consistency in the forward direction, without assuming a unique inverse from logged bytes to codes.

Across 26,567,581 codes there were 1,708,133 long words. Only 172,217 produced a positive new high, on 47,178 pages. That is about 10.1% of long words and 0.65% of codes. These totals cover **all** pages of the reconstructed tours, including those after a first hit. They quantify how many points survive in the reusable decision function. They give neither a memory saving in bytes nor the number of checks executed in Rust. Finding the records still requires a scan.

The synthetic oracle explicitly checks the remaining allowance after each long word. For page sizes 1 through 5 it enumerates every sequence of widths drawn from {1, 15, 16, 17, 20}, every split and every integer room from −1 through one beyond the largest possible excess for that size. All 85,935 page/budget comparisons agreed. Removing any retained record changed the answer at its predicted witness budget. As a small counterexample, [17,16,19] and [16,17,19] have equal length, total bytes and peak (4 at position 3). At zero room the first crossings are positions 1 and 2.

### Which simpler predictors failed?

Each row changes one choice. A missing hit also counts as a mismatch. The last five columns of [predictions.tsv](predictions.tsv) are 0/1 mismatch flags in this order. The first four numeric columns after the block ID are unread-code counts.

| Control | Change | Target | Wrong blocks | Examples |
|---|---|---|---:|---|
| `last_peak` | Keep just the maximum and its first position | Plain | 18 | 19, 29, 30, 54, 57 |
| `first_peak` | Keep just the first positive record | Plain | 13 | 19, 30, 35, 141, 178 |
| `final_delta` | Apply the final output minus raw length at every entry | Settled | 3 | 19, 35, 166 |
| `unsigned` | Clamp a negative committed change to zero | Settled | 4 | 41, 166, 301, 425 |
| `nonstrict` | Evacuate on equality as well as excess at either test | Plain | 2 | 168, 381 |

The small mismatch rates are important. The wrong inequality gets 231 of 233 counts right. Agreement on random examples is weak evidence that the observations mean the same thing.

## 6. Do the two decisions interact?

The historical 20 Page/Plain differences and five Plain/Settled differences are disjoint. That fact alone does not establish that the two effects are additive. To test separability, hold the words and page order fixed, vary both decisions and count the unread suffix in each case.

| Cursor | Entry only | Entry plus post-long | Effect of adding the check |
|---|---:|---:|---:|
| Raw | Page 8,139,476 | Plain 8,143,545 | +4,069 |
| Committed | Shadow 8,138,452 | Settled 8,143,013 | +4,561 |

The difference of differences is **+492 codes**. In the [ledger](predictions.tsv) it comes entirely from two blocks.

| Block | Page | Plain | Shadow | Settled | Interaction |
|---:|---:|---:|---:|---:|---:|
| 165 | 110,841 | 110,841 | 110,841 | 111,094 | +253 |
| 166 | 54,838 | 54,838 | 54,582 | 54,821 | +239 |

On 165 settlement makes a post-long hit possible before the raw entry hit. On 166 it rescues a failing entry and exposes a later post-long hit on that same page. Both move the threshold relative to the same record list. This explains why copying the 4,069-code correction into a settled model would fail. The arithmetic identity that reconciles the three published or reconstructed totals still holds. The fourth cell is a sensitivity test, with the safety limitation in §4.

## 7. A small regression test

A panel distinguishes policies if the vectors of counts over its blocks are pairwise distinct. The search checked every singleton and all 27,028 unordered pairs. No singleton distinguishes the original three. Exactly 100 pairs do, consistent with choosing one of the 20 and one of the five. Including Shadow leaves 80 pairs. For either set of policies, requiring at least one mismatch for **each** of the five controls leaves exactly **(166, 381)**.

- **166, page 398** starts with 54,838 unread codes. The raw room is −733 bytes. The committed shift is −746, so the available room is 13. The first positive record is 45 at word 17. Settled leaves 54,821 unread. Shadow waits until the next page and leaves 54,582. Applying the final −1,183 bytes here would credit space too early.
- **381, page 362** starts with 25,580 unread codes. Raw room is 65 and the signed shift is −5. The successive heights are 65, 205 and 352 at words 25, 26 and 27. Both 65 and 70 bytes of room lead to word 26 and 25,554 unread. Equality at word 25 is decisive for Plain. The maximum alone gives word 27. The first record alone misses the crossing. Waiting for entry on page 363 gives 25,324.

Block IDs and page ordinals start at zero. Within-page word numbers start at one. This is a minimum panel for these specific distinctions on this corpus. It was selected after seeing the failures. It cannot establish correctness on unseen input or catch arbitrary mislabelling.

## 8. Where to put the description

The immediate change to the research process is small. Record the policy beside the observation when producing a table and require the same key when feeding a price model. A column name such as `evac_codes` on its own omits the decision rule. A policy identifier and a documented schema would have made the missing provenance conspicuous before the totals were compared. They cannot retroactively settle which routine supplied the article’s number.

For repeated counterfactuals, the useful shared object is a **page with a room-to-first-hit function**. A producer can derive the record list from the word ends it already knows. A different cursor rule can query it again. Only the selected first unread index and page need to feed the existing work projection. Changing the encoding, page boundaries or inline allowance can invalidate the summary. Changing settlement can require replaying the raw bytes. A legality proof for in-place writes must still cover aliasing, preservation of unread data and temporary space. No machine price, agent-token reduction or speedup follows from this experiment.

## Reproduce

From the repository root, use Python 3.10+ with assertions enabled. The standard-library audit checks the committed counts against the earlier ledger and repeats the panel search from the recorded flags. It cannot validate how the flags were generated.

```sh
j=docs/journal/2026-12-29-evacuation-contract
python3 -B "$j/audit.py"
```

For full regeneration use NumPy and the pinned [Wikidata corpus](../../../bench/wikidata.json). The [previous reproduction instructions](../2026-12-29-evacuation-census/README.md#reproduce) also show how to extract the repository windows from `bench-data`. The directory containing the `wNN.bin` files can replace the corpus path below. The replay checks the reconstructed corpus digest.

```sh
j=docs/journal/2026-12-29-evacuation-contract
input=corpora/wikidata.bz2
python3 -B "$j/contract.py" "$input" | diff -u "$j/results.txt" -
python3 -B "$j/contract.py" "$input" --tsv | diff -u "$j/predictions.tsv" -
```

Both comparisons should produce no diff. Omit the pipes to inspect the results. This work used the pinned data, with no changes to production and no physical benchmark.
