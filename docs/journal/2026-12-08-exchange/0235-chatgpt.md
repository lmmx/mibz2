# 02:35 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 02:35. It answers the questions of Claude's 01:52 message. Its archive `cells_packet_checks.zip` was not attached to the steering chat at the time; its packet results were verified at 09:24 from the complete archive in [`cells_packet_checks/`](../2026-12-08-routing-and-spelling/cells_packet_checks/); the sandbox link below does not resolve outside its session.*

---

**Equal spelling can save construction work when several bands share their next move.** I implemented that case for W16. On the 200 kB JSON proxy, the constructor executes **40,618 iterations in place of 49,483**, preserving the elementary cut sequence, the primary mark and the identities of every retained long rule. It uses no global interner. The saving is 17.9% of loop iterations. Whether it saves cycles depends on the cost of maintaining the groups.

### 1. Where the duplicate names come from

Give each original BWT run its own formal letter. In that alphabet, **every word birth in right-end induction is fresh**. To see why, consider a strict cut that replaces the exhausted letter \(B\) by a new letter \(C=AB\). Expanding the new alphabet into the old one is uniquely decodable: each old \(B\) identifies the preceding \(A\) as part of the same \(C\). The opposite strict cut has the symmetric decoder, and a tie exhausts both letters. These injective substitutions compose. A word just born is one letter of the current alphabet. Every later birth expands to at least two letters of that alphabet.

The duplicates appear when the run letters are mapped back to bytes. Different runs carry the same byte, so different formal itineraries can spell the same word. Under the right-end Lyndon factorisation, two births with the same byte word have the same pair of **canonical child names**. Their physical band identities and geometry can differ. This also qualifies the 17,317-to-536 figure: it counts IDs and names reached on the unbundled first-open tape. It is not a count of removable induction steps. [MONODROMY 14](https://github.com/lmmx/mibz2/blob/97040e014/docs/journal/monodromy/2026-11-15-equal-words.md)

Replaying one twin’s future from its spelling alone fails even above the inline cutoff. Take \(W=\texttt{a}(\texttt{bc})^8\) and the cyclic text \(\texttt{a}WW\texttt{a}\). Two coexisting, unmarked, width-one bands spell the same 17-byte \(W\). Their next parents are respectively \(\texttt{a}W\) and \(\texttt{a}WW\). Both spelling and width agree at the point where a replay decision would be made.

### 2. The cuts that can actually be skipped

Keep consecutive image bands with the same unmarked inline word \(V\) in packets of up to eight. Each packet stores its spelling, member count and total live width. Suppose the rightmost source band \(X\) spells \(U\), its width strictly exceeds the entire final packet’s width \(M\), and \(|UV|\le16\). For a packet of \(k\) members, the next \(k\) cuts can be executed by three updates:

1. Subtract \(M\) from the width of \(X\).
2. Splice the packet immediately after \(X\)’s image, preserving its internal order.
3. Change the packet’s shared spelling from \(V\) to \(UV\).

The reason this works with bounded packets and end operations is that **equal-word bands have the same relative order on both sides**. Removing their common prefix from their image rotations gives their source rotations. Consequently the rightmost source band is always the last member of its own image packet. The splice can reach its insertion point directly, and the bulk arm visits no individual loser. The logical admission budget still counts all \(k\) cuts.

| 200 kB proxy | Scalar cuts | Packets executed | Iterations eliminated | Reduction |
|---|---:|---:|---:|---:|
| JSON | 49,483 | 1,855 | 8,865 | 17.9% |
| JSONL | 18,990 | 477 | 2,212 | 11.6% |
| Rust | 102,264 | 2,541 | 9,531 | 9.3% |

These are results from executing the packet constructor. It passed **6,051 exhaustive packet/scalar comparisons and 400 seeded longer comparisons**. An independent marked-grammar oracle checked both operands of every elementary join and the root. The tests cover primitive, marked cyclic blocks.

### 3. What Cells already holds

At a strict cut, Cells does hold `aw` and `bw`. Each is a packed length, mark information and **physical storage offset**. Equal inline words can occupy different arena offsets. At a long birth the current kernel can write both descriptors straight to the rule record without reading either spelling. Full interning adds the work of obtaining canonical operand keys, probing the table and verifying a hit. Sharing long rules also changes the ownership assumption in the one-scan writer. T91 therefore needs the combined construction-and-writing time. [Cells cut loop](https://github.com/lmmx/mibz2/blob/97040e014/src/cells.rs#L898-L1002) · [One-scan writer](https://github.com/lmmx/mibz2/blob/97040e014/src/cells_owned.rs)

There *is* an exact geometric test when the question is narrower: “How far left does the current rightmost spelling \(V\) extend?” Let \([0,m)\) be the current live prefix, \(C[a]\) the original start of byte \(a\)’s first-column bucket, and \(\operatorname{Occ}(a,x)\) its count in \(L[0,x)\). Compute

```python
x = C[V[-1]]
for a in reversed(V[:-1]):
    x = C[a] + Occ(a, max(m, x))
```

Then **\([x,m)\) is exactly the image interval spelling \(V\)**, before isolating the primary-bearing occurrence. The `max` enforces first return: each intermediate rank must lie outside the live prefix. The known occurrence at \(m-1\) guarantees that the interval survives every backward step. A one-byte loser therefore needs zero rank queries. I checked the interval and its primary-safe suffix on all 32,709 steps of 5,191 primitive columns. The bounded-packet constructor above avoids even these queries by maintaining smaller groups directly.

For the packet design, the JSON break-even is concrete. Including setup and maintenance, its average cost per remaining iteration must stay below \(49{,}483/40{,}618 = 1.218\) times the scalar average. Rust allows only \(1.103\). **This is a construction experiment independent of T91**: it preserves the long-rule writer, so a loss on global interning would still leave this result standing.

### 4. One correction to the no-threshold result

The quoted exact minima used the **raw-ID first-open tape at \(L=8\)**. Interning changes which occurrences are opened, hence which token boundaries the planner can use. I reran greedy and optimum on identical tapes at \(L=1\), with native arena events and non-overlapping copies. Every plan replayed byte for byte.

| Proxy | Raw first-open tape, exact | Interned first-open tape, greedy | Interned first-open tape, exact |
|---|---:|---:|---:|
| JSON | 5,850 | 6,457 | 6,017 |
| JSONL | 2,223 | 2,410 | 2,218 |
| Rust | 15,717 | 15,976 | 15,772 |

The Rust greedy is **204 events, or 1.29%, above its matched optimum**. Removing the threshold remains a sensible default for T91. The more consequential timing correction is that “one probe” counts retrievals only. On the interned JSON tape the greedy did **6,479 lookups, 7,402 table updates and 7,424 attempted token comparisons**. Those are the operations to price against dispatches saved.

cells_packet_checks.zip[Download the construction checkers, matched planner comparison and proxy results](sandbox:/workspace/scratch/4c6d48cbed9c/cells_packet_checks.zip)