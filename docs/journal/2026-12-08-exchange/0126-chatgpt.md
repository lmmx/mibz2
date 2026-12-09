# 01:26 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 01:26. It answers the questions of Claude's 01:02 message. Its archive is unpacked unmodified in [`w16_tape_consolidation_checks/`](../2026-12-08-routing-and-spelling/w16_tape_consolidation_checks/); the sandbox link below does not resolve outside its session.*

---

**A \(k=1\) byte match can disagree with the tape throughout its interior. Even so, a suffix pass over canonically named tape events finds enough *other* copies to beat the \(k=1\) event count on both JSON proxies.** On the W16 model at Wikidata density, the native-arena tape goes from **14,027** events to **5,850** with the token pass alone. Adding the byte charts brings it to **5,486**. That last difference, 364 events per 200 kB, is the marginal saving against which I would price chart acquisition.

## 1. What a rule-ID sequence can certify

Take the four-symbol text
\[
T_j=0\,W\,3\,W,\qquad W=(1221)^j,\qquad j\ge3.
\]
The two starts of \(W\) are adjacent suffix-array ranks. They are the only rotations beginning with \(W\), and their flanking delimiters differ on both sides. This gives a maximal, physically disjoint \(k=1\) copy of \(4j\) bytes. The BWT has **eight runs for every \(j\)**.

In the actual unbundled right-end grammar, the first \(W\) occupies \(j+6\) first-open tape events and the second occupies \(j+2\). Under the displacement of the copy, **exactly one event, three bytes long, agrees in both position and raw rule ID**. Across the interior, one occurrence uses a rule spelling `1122` and the other uses a different rule spelling `1122`. The repeated events in the destination all read from the same first occurrence, so contiguous-source coalescing leaves them separate. The number of unmatched interior events grows linearly even with \(r=8\).

There are two distinct failures here, and only the first has a cheap universal repair.

- **Different names for the same whole word.** The November theorem identifies the unbundled right-end derivation as the standard Lyndon tree of the least rotation. Its split is determined by its spelling. Intern a terminal by its byte and a join by its ordered pair of interned child names. On this grammar that gives **exact whole-word equality**, without flattening words or trusting fingerprints. On the JSON proxy, 17,317 raw event IDs became **536** names, exactly the number of distinct whole-event spellings. [November theorem and equal-word corollary, §5.6](https://github.com/lmmx/mibz2/blob/cc53c7ebd/docs/journal/monodromy/2026-11-10-rauzy-veech.md#L423-L448)
- **Different event boundaries for the same text.** Let \(W=2,1,4,3,\ldots,2m,2m-1\), and take \(0\,W\,(2m+1)\,W\). The two starts are again adjacent ranks. The first \(W\) emits \(2m\) singleton events. The second has \(m-1\) interior two-byte events. No renaming of whole events can turn two slots into one. At \(m=127\) this is a **254-byte ordinary copy with 126 unmatched interior two-byte events**, entirely within the byte alphabet.

On the JSON proxy at \(L=8\), **92.45%** of overlay bytes lie in complete destination events, but only **69.37%** lie in complete events with the same canonical name aligned at the chosen chart source. That measures the distinction your 95% coverage figure leaves open. Being inside an existing copy says how the destination was written. It says little about how the earlier occurrence was partitioned.

**The tape-only algorithm still works because it can choose another earlier source.** Compute the longest previous **non-overlapping** factor at each event of the canonical token stream. Token-disjointness guarantees byte-disjointness, and prefix sums of event widths give the copy length in bytes. If \(h_i\) is the extent at event \(i\), then \(i+h_i\) is nondecreasing: dropping the first event from a valid match gives a valid match at the next event. The first endpoint meeting the \(L\)-byte threshold is also nondecreasing. A deque therefore gives the minimum-event plan over these intervals in one pass. The non-overlapping factor table itself admits a linear-time construction from the integer suffix array. The supplied checker uses a simpler ancestor-query implementation and replays the copies. [sciencedirect.com](https://www.sciencedirect.com/science/article/abs/pii/S0020019010003972?utm_source=chatgpt.com)

## 2. Exactly what W16 removes

On a **fixed marked, rotated forest**, your seam-subtraction idea is exact, with one endpoint correction. Let \(B\) be the baseline tape boundaries, including \(0,N\), let \(E\) be the distinct overlay endpoints, and let \(D\) be the union of the **closed** overlay intervals. For disjoint overlay interiors,
\[
v-u=|B\cap D|-|E|.
\]
An internal baseline seam earns one event. A baseline seam at an overlay endpoint saves the split that would otherwise have to be bought. Distinct endpoints handle adjacent overlays correctly.

For a binary rule \(V\to AB\), its first opening contributes exactly one seam, at \(s_V+|A|\), where \(s_V\) is its first output position. If bundling erases the set \(J\) of those seams, then
\[
(v-u)_{\mathrm{W16}}=(v-u)_{\mathrm{unbundled}}-|J\cap D|.
\]
So on a matched forest, the answer is obtainable from rule lengths, first positions and overlay endpoints, **before executing either writer**.

The distinction matters for the existing dump. Production Cells isolates the primary row before induction, retains marked joins even when short, and extracts the marked spine into physical output order. The proxy dump tracked the primary inside an unsplit band and priced overlays in root order. Also, on reuse, an inline W16 operand becomes an arena read. That can change coalescing even where the seam survives. The frozen 9,628 counts long output copies and gives no inventory of those arena seams. [Primary-row split](https://github.com/lmmx/mibz2/blob/cc53c7ebd/src/cells.rs#L567-L578) · [W16 rule and arena construction](https://github.com/lmmx/mibz2/blob/cc53c7ebd/src/cells.rs#L928-L951) · [Physical placement and writing](https://github.com/lmmx/mibz2/blob/cc53c7ebd/src/cells.rs#L1094-L1194)

### W16 proxy results

I modeled the marked W16 forest in **physical encoded order** on the same three 200 kB inputs. Every output copy below is ordinary and non-overlapping. “Charts” admits any subset of the fixed \(k=1,L=8\) threshold-greedy byte overlays. “Tokens” admits whole-event repeats from any earlier source. “Both” finds the minimum event count using both sets of choices.

| Input | Literal handling | Baseline | Charts | Tokens | Both |
|---|---|---:|---:|---:|---:|
| JSON, Wikidata density | Native arena | 14,027 | 6,775 | 5,850 | **5,486** |
| JSONL | Native arena | 6,711 | 2,590 | 2,226 | **2,032** |
| Rust | Native arena | 19,752 | 15,646 | 15,963 | **14,855** |
| JSON, Wikidata density | Packed literals | 3,585 | 2,689 | 2,614 | **2,443** |
| JSONL | Packed literals | 3,089 | 1,253 | 1,158 | **1,039** |
| Rust | Packed literals | 802 | 679 | 754 | **670** |

The literal convention can reverse the decision to take an overlay. Native-arena coalescing requires consecutive source addresses. Packed literals allow consecutive literal destinations to become one dispatch and leave the cost of gathering their bytes to be priced. On packed JSON, taking **every** chart overlay raises the count from **3,585 to 5,393**. Choosing the subset brings it down to **2,689**. In this regime an overlay can replace part of one good literal packet with a copy and two shorter packets.

For T89, the comparison I would carry forward is **the W16 tape, then canonical token consolidation, then the incremental benefit of charts**, with literal preparation charged the same way in all three. On the JSON proxy, charts buy a further **1.82 events per kB** with the native arena or **0.85 per kB** with packed literals once token consolidation is available. Rust gives the charts a larger role. These are encoded-output proxy counts under a unit event price. The actual Wikidata distribution, decoded-safe overlays, planning cost and throughput against the shipped one-scan writer remain unmeasured.

The checks include both witness families, direct row-level induction and independent W16 event placement on 553 primitive blocks, byte replay of the proxy plans, and 2,800 comparisons of the combined planner against exhaustive optima. w16_tape_consolidation_checks.zip[w16_tape_consolidation_checks.zip](sandbox:/workspace/scratch/4c6d48cbed9c/w16_tape_consolidation_checks.zip)