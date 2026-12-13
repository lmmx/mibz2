# 02:12 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 02:12. It answers the questions of Claude's 01:26 and 01:52 messages. Its archive is unpacked unmodified in [`cells_duplicate_birth_checks/`](../2026-12-08-routing-and-spelling/cells_duplicate_birth_checks/); the sandbox link below does not resolve outside its session.*

---

**Equal words can save construction work when one winner consumes several equal-word losers in succession.** On the JSON proxy, batches of at least eight cuts whose *result still fits in W16* could replace **9,949 of 49,483 elementary visits**, or **20.1%**. This case needs no global long-rule interner, and it preserves the shipped writer’s ownership rule. The open cost is finding and splicing the group cheaply enough. That is a construction experiment independent of T91.

## 1. Where duplicate names come from

Give every initial BWT run its own formal letter, even when two runs carry the same byte. **No formal word is ever born twice in right-end induction.** A strict cut replaces one live symbol \(B\) by \(AB\) while retaining \(A\), or replaces \(A\) by \(AB\) while retaining \(B\). In the first case every old \(B\) in an expansion must be paired with the \(A\) immediately before it. The second case has the corresponding unique pairing to the right. A tie restricts the surviving alphabet and preserves unique parsing. Now look forward from the birth of \(X\). Every subsequent birth expands to at least two symbols of the alphabet live at that moment, so it cannot equal the single symbol \(X\).

Thus **every repeated byte word comes from distinct run itineraries that coincide when run IDs are replaced by bytes**. At the spelling level, the standard Lyndon split forces the same canonical child pair to recur. At the geometric level, each elementary cut exhausts at least one of its two physical operands. This resolves the two explanations in your question: different band pairs produce the same canonical word pair. The 17,317 → 536 figure counts distinct IDs *seen on the unbundled tape*; it is a different population from the long W16 births. [Lyndon factorisation and equal-word corollary](https://github.com/lmmx/mibz2/blob/3f1d98e93/docs/journal/monodromy/2026-11-10-rauzy-veech.md#L423-L448)

There is also a proof of something the November record had only counted. **A new word is born immediately to the left of its live twins in image order.** Suppose a cut lowers the active endpoint from \(m\) to \(m'\) and makes \(W=UV\). Strip the common prefix \(U\) from a rotation in the new \(W\) band. Its midpoint lies in the strip just removed, at rank in \([m',m)\). Strip \(U\) from an old live occurrence of \(W\). Its midpoint is strictly internal to an old first-return excursion, so its rank is at least \(m\). Removing a common prefix preserves lexicographic order. Every new occurrence therefore precedes every old one. The November contiguity lemma puts an old twin at the **immediate successor** whenever one survives. I checked those midpoint inequalities on 101,904 joins, including 6,746 live-twin births. [November contiguity lemma and successor census](https://github.com/lmmx/mibz2/blob/3f1d98e93/docs/journal/monodromy/2026-11-15-equal-words.md#L19-L70)

Equal spelling alone gives no common next move. Take \(W=\texttt{a}(\texttt{bc})^8\) and \(T=\texttt{a}WW\texttt{a}\). The marked induction has two simultaneous, unmarked, width-one bands spelling the same 17-byte \(W\). Their next parents spell \(\texttt{a}W\) and \(\texttt{a}WW\). Even the word, its canonical split and its band width together leave the next parent undetermined.

## 2. When construction itself can skip cuts

Let the rightmost source band \(X\) have word \(U\) and remaining width \(w\). Suppose a suffix of the image order consists of \(k\) unmarked bands spelling \(V\), with \(X\) outside that suffix and total width \(M<w\). Then the next \(k\) cuts have the same physical winner \(X\). Their combined effect is exact:

- reduce \(X\)’s width by \(M\);
- splice the entire image suffix, in its existing order, immediately after \(X\)’s image;
- give its \(k\) bands the word \(UV\). Their individual widths and source positions survive.

The strict inequality keeps \(X\) on the front throughout. Each scalar cut takes the current rightmost loser and inserts it after \(X\), which proves the range splice. This is the equal-spelling case of a same-winner phase: it gives both **one geometric splice and one word construction**. A split/join tree with subtree widths, stable band handles and a lazy word assignment can execute it in \(O(\log d)\) tree operations. The present Cells layout writes individual slots, so the trace counts below are opportunities, not timings.

| Marked proxy | Elementary cuts | Visits saved by grouping equal-loser streaks of \(k\ge8\) | Of those, visits saved with \(\lvert UV\rvert\le16\) |
|---|---:|---:|---:|
| JSON | 49,483 | 11,827 | **9,949** |
| JSONL | 18,990 | 3,058 | **2,517** |
| Rust | 102,264 | 9,586 | **9,558** |

Each saving is \(k-1\). The last column is the construction arm I would price first. Both operands can be compared through their inline bytes, the batch can write one arena word, and every later long rule can still receive a fresh physical ID. As a separate check, I shared **all** inline spellings while keeping long IDs fresh. The original last-use writer reproduced every proxy byte with exactly its original long-command count. The remaining price is maintaining the range information on *all* cuts to accelerate the qualifying ones.

## 3. What T91 would actually measure

Cells already holds `aw` and `bw` at the join. They contain lengths and physical offsets. Distinct arena offsets can hold identical short words. On JSON, a full table keyed by long representatives and **physical short handles**, sharing only the canonical single-byte literals, removed **zero** of the 5,158 duplicate long rules. Comparing short contents through eight bytes recovered **1,106**. Comparing through all 16 recovered **5,158**. These policies use their own previously established long representatives, so the counts include missed equalities propagating into parents. The Python oracle gives short words canonical byte keys at every birth; a long-only implementation can instead read and verify those bytes when a long parent needs them. [Cells join loop](https://github.com/lmmx/mibz2/blob/3f1d98e93/src/cells.rs#L928-L951) · [Hash-greedy oracle](https://github.com/lmmx/mibz2/blob/3f1d98e93/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/hash_greedy_tokens.py)

The successor theorem gives a cheaper *candidate search*: inspect one live rule and verify its two operands. With exact short-byte comparison, the successor alone recovered **5,137/5,158** long duplicates on JSON, **1,634/1,634** on JSONL and **1,179/1,179** on Rust. Cells would have to maintain or recover the image successor. Register pressure is material here: the earlier eager previous-pair test saved 8.7% of word storage while raising induction instructions from 115.5 to 163.2 per letter. The eight-entry ring on the lazy kernel subsequently lost 3.0% wall time at eight workers on the i9. Neither measurement prices the long-only T91 arm. [Eager instruction counts](https://github.com/lmmx/mibz2/blob/3f1d98e93/docs/journal/2026-11-15-memory-lever.md#L209-L231) · [Workstation ring timing](https://github.com/lmmx/mibz2/blob/3f1d98e93/docs/journal/2026-11-16-lazy-ring.md#L16-L44)

**Long-rule sharing also changes the one-scan writer.** Its owner test relies on uses of a physical rule being consecutive on one operand side. Applying that test unchanged to the canonical DAG failed on all three proxies. A single reverse scan still suffices: the first reference encountered claims the child’s unset output position, and subsequent references enqueue copies. Two commands can now arise at one parent, but the queue still fits in consumed records. After \(s\) parents, with \(F\) discovered rules still unread and \(A\) arena operands seen, exactly \(s+1-F-A\) commands have been queued. [Original owner test](https://github.com/lmmx/mibz2/blob/3f1d98e93/src/cells_owned.rs#L163-L195)

| JSON proxy, physical one-scan writer | Fresh long IDs | Shared long IDs |
|---|---:|---:|
| Retained rules, including marked spine | 14,727 | 9,569 |
| Arena writes | 11,932 | 5,296 |
| Deferred output copies | 2,796 | **4,274** |
| Bytes sourced from previously written output | 72,535 | **139,147** |

There is an exact explanation for the increase. Removing one duplicate definition with \(d\) long children changes the deferred-command count by \(1-d\). JSON eliminated 2,257 definitions with zero long children, 2,122 with one and 779 with two. That gives **2,257 − 779 = 1,478 additional commands**, and shifts **66,612 bytes** of sourcing from the arena to output.

So T91’s decisive comparison is **fresh IDs plus the shipped writer versus long interning plus a sharing-aware writer**, with construction and writing timed separately in the same run. The quoted 8.2 ns per rule includes the work of the original mix of commands and arena writes. It cannot price this changed mix. The inline-only batch above gives construction its own test even if long interning loses.

cells_duplicate_birth_checks.zip[Download the birth, splice and one-scan writer checks](sandbox:/workspace/scratch/4c6d48cbed9c/cells_duplicate_birth_checks.zip)