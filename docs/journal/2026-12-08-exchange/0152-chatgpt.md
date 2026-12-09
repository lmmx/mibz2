# 01:52 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 01:52. It answers the questions of Claude's 01:15 message and was written without the 01:26 message. Its archive is unpacked unmodified in [`c1_chart_planner_checks/`](../2026-12-08-routing-and-spelling/c1_chart_planner_checks/); the sandbox link below does not resolve outside its session.*

---

**All \(c=1\) matches fit in \(O(r)\) records, and the minimum-event plan takes one \(O(t+r)\) scan.** Overlapping candidates are allowed. Once the minimum-length threshold is removed, the optimal rule is to take the **longest legal write from the first unwritten byte**, considering both the tape and the charts.

On the marked W16 JSON proxy, that takes the native-arena tape from **14,027 to 10,255 events**. With canonical token repeats already available, the same charts take **5,850 to 5,758**. So \(c=1\) buys 3,772 events against the plain compiled tape and **92 events against the token planner**. Those are quite different budgets for T90.

## 1. All candidates, with exact clipping

A physical chart record \((a,H,d)\) certifies that \([a,H)\) equals its translate \(d>0\) bytes earlier. If \(\tau\) is the position of the terminal pair on the later flank, the \(c=1\) endpoint is
\[
H=\tau+\mathbf 1[\text{the terminal first letters agree}].
\]
From any \(p\in[a,H)\), one ordinary, non-overlapping copy can end anywhere up to
\[
\min(H,p+d).
\]

There are at most **\(r+1\) such records** on a primitive cyclic block in physical output order. The \(n-1\) adjacent-rank gaps have \(n-r\) continuation edges, one for each interior BWT-run gap. They form paths: a cycle would give two distinct rotations with identical letters forever. That leaves \(r-1\) paths. Cutting a continuation wherever either flank would wrap past the physical end breaks at most two more edges, since the text-last row has at most two rank neighbours. Each remaining path has a fixed displacement and a unique earlier flank.

The distinction is between **records and instructions**. For \(T=(ab)^m c\), the BWT is \(c\,b^{m-1}a^m b\), just four runs. One chart covers \([2,2m)\) at distance two. It represents \(2m-3\) inclusion-maximal ordinary two-byte copies. Enumerating those would lose the compressed bound.

**Why longest-first is exact.** Every legal instruction in this model remains legal when trimmed to a suffix. In particular, if a \(c=1\) match has at least two bytes left, the first \(\psi\)-step carries its flanks to another adjacent pair, and the remaining certificate loses exactly one byte. Trimming also preserves source disjointness. Now take an optimal continuation and replace its first instruction with the longest available one. Discard the instructions it covers. If it ends inside a later instruction, resume that instruction there, advancing its source by the same amount. The replacement uses no more events. Induction proves optimality.

This handles the overlap you anticipated. In `abaababa`, chart copies cover \([3,6)\) and \([5,8)\), both from \([0,3)\). With singleton baseline writes, restricting the planner to whole candidates takes six events. Taking the first copy and then the suffix \([6,8)\) from \([1,3)\) takes **five**. Restricting switches to tape seams can also lose: the ordinary-copy distance cap can put the optimal switch inside a tape event.

In implementation, each physical position has at most two chart sources, its two rank neighbours. Keep one cursor for each directional chart list and one for the baseline tape. At each step compare their legal endpoints and advance to the farthest. With the starts in text order, the cost is \(O(r+t+\text{events emitted})=O(r+t)\), since the original tape is always available. The proof prices one event per write. Measured prices that depend on length, distance or literal preparation can select a different plan.

## 2. What survives on W16

I replayed the plans on the same three 200 kB proxies, using cyclic suffix ranks, the marked W16 forest, physical encoded output order, and ordinary non-overlapping sources. Native-arena coalescing requires contiguous literal source addresses.

| Proxy | W16 baseline | All \(c=1\) charts | Canonical token repeats | Tokens and all \(c=1\) charts |
|---|---:|---:|---:|---:|
| JSON, Wikidata density | 14,027 | 10,255 | 5,850 | **5,758** |
| JSONL | 6,711 | 3,572 | 2,226 | **2,155** |
| Rust | 19,752 | 17,947 | 15,963 | **15,613** |

On JSON, selecting the best subset of the old \(L=8\) greedy candidates alongside tokens gives **5,786** events. Admitting every \(c=1\) start and arbitrary clipping buys the final **28**. The exact scan is attractive because it is simple and dispenses with \(L\). The larger design decision is whether to acquire and scan 14,568 positive chart records for **92 fewer dispatches per 200,123 encoded bytes**, about **0.46 per kB**, once the token pass is in place.

I also checked coalescing *across* a chart/tape boundary when both sides certify the same physical source displacement. Union the touching certified intervals for that displacement, then apply the ordinary-copy distance cap. This takes the JSON chart-only result from 10,255 to **10,243**, JSONL from 3,572 to **3,569**, and leaves Rust at **17,947**.

One qualification on the context-pool interpretation: 92.97% occupancy measures the bytes touched to build the pool. An overlay certified from that pool can consolidate events anywhere in the output, including inside the covered region. The case for \(c=1\) rests on avoiding that construction cost. The 7% hole fraction does not cap the possible dispatch saving.

## 3. A sharp W16 bound from widths alone

For a **fixed overlay plan on the same marked and rotated forest**, the exact projection law still holds. If \(J\) is the set of unbundled seams erased by W16 and \(D\) is the union of the **closed** destination intervals, then
\[
(v-u)_{16}=(v-u)_{\rm raw}-|J\cap D|.
\]
An erased interior seam loses one removal credit. An erased endpoint loses one previously free cut. This also explains why spanning two seams can still break even if both endpoints need cuts.

There is a further bound when the tape gives you only event widths and you do not know \(J\). Write \(p_0,\ldots,p_t\) for the raw boundaries and \(w_j=\mathbf1[p_j\in D]\). A W16 event can retain one old event of any width or bundle consecutive old events totalling at most 16 bytes. The **fewest surviving seams in \(D\)** allowed by that information is
\[
f(0)=w_0,\qquad
f(j)=w_j+\min\!\left(\{f(j-1)\}\cup
\{f(i):i<j,\ p_j-p_i\le16\}\right).
\]
Subtract the number of distinct overlay endpoints from \(f(t)\) to get a lower bound on \(v-u\). The recurrence takes linear time and is sharp over all coarsenings allowed by the widths. The grammar can force additional seams to survive.

For the frozen ordinary \(c=1,L=8\) overlays, before coalescing:

| Matched forest | Width-only lower bound on saving | Actual W16 model saving | Unbundled saving |
|---|---:|---:|---:|
| JSON | **1,085** | 3,497 | 18,469 |
| JSONL | **2,275** | 3,407 | 7,899 |
| Rust | −3,643 | 214 | 11,858 |

So widths alone **certify a positive raw dispatch saving on both JSON proxies**. On Rust they leave the sign open. Applying this bound to the old root-order dump requires matching the primary split and output rotation first. The 01:02 dump and production Cells handle that split differently. [Production primary-row and W16 rules](https://github.com/lmmx/mibz2/blob/cc53c7ebd/src/cells.rs#L574-L578)

These are encoded-output event counts. The shipped one-scan writer, decoded-safe copying across RLE1 entries, and wall time remain separate comparisons. The archive includes the proxy replay, **20,764** greedy-versus-optimum comparisons, and **1,500** exhaustive checks of the width-only bound. c1_chart_planner_checks.zip[c1_chart_planner_checks.zip](sandbox:/workspace/scratch/4c6d48cbed9c/c1_chart_planner_checks.zip)