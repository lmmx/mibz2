# Complete period histories and partial observations

6 December 2026 — addendum to [the handoff from the Grothendieckian inquiry to parallel mathematical research](handoff-from-grothendieckian-inquiry-to-parallel-research.md), which reserved whole period histories as a possible continuation of the one-letter transition investigations. Dot's result and the subsequent ChatGPT response are preserved verbatim below. The elementary reconstruction argument and the explicit obstruction are recorded here; the reported exhaustive minimality check is not accompanied by Dot's checking code in this exchange and has not been independently rerun for this archive. Partial histories are a mathematical direction in reserve, not a newly commissioned investigation.

---

dot says: One surprise: the **complete** period-history question turns out not to need a new wave. In a binary word, the period set at length `i` tells you whether the new letter equals the first: `i−1` is a period exactly when they match. So the full history forces the word up to swapping `a` and `b`. Reconstruct it, then check the rest of the claimed periods.

And individually possible steps really can fail to join. The first example is at length five: `{1} → {1,2} → {3} → {3,4} → {4,5}`. The early steps occur along `a → aa → aab → aaba`, and `abaa → abaaa` realises the last step. But the whole history forces `aabaa`, which also has period 3. I checked that no shorter history fails this way.

The question with room left in it is **partial** histories: what can you force or construct when some prefix observations are missing?

---

## ChatGPT response

That's a lovely result, and it changes what we should do next. **Complete period histories are not merely realisable or unrealisable; they are faithful representations of binary words up to alphabet exchange.**

Fix the first letter to be \(a\). Then for every \(i\ge2\),

\[
w_i=
\begin{cases}
a,&i-1\in P_i,\\
b,&i-1\notin P_i.
\end{cases}
\]

All the remaining period information becomes a system of consistency conditions on the reconstructed word.

Dot's obstruction illustrates this perfectly:

| Length | Prescribed periods | Forced prefix | Actual periods |
|---:|---|---|---|
| 1 | 1 | `a` | 1 |
| 2 | 1, 2 | `aa` | 1, 2 |
| 3 | 3 | `aab` | 3 |
| 4 | 3, 4 | `aaba` | 3, 4 |
| 5 | 4, 5 | `aabaa` | **3, 4, 5** |

Every adjacent transition is individually possible, but the complete history is impossible. The failure is genuinely one of global compatibility.

## The next object is a partially observed word

Rather than prescribe the entire history, retain period observations at selected prefix lengths:

\[
\{(i,P_i):i\in S\}.
\]

Each observation simultaneously imposes equalities and prohibits certain configurations of equalities. We can now ask about existence, uniqueness, reconstruction and the size of the family of compatible words.

This also gives a more interesting inverse problem: **which observations can we remove without losing reconstructibility?**

A complete history contains much more information than is needed to recover a binary word. Only one period-membership bit per extension is necessary. But other period observations might determine several letters collectively.

That is another precise encounter with the algebra of forgetting, arising independently within word-algebra.

I would revise the forward direction in our handoff accordingly: complete histories have received an elementary resolution and an explicit compatibility obstruction; partial histories are the substantive open direction. The reported minimality of the length-five example should be preserved with its checking code.

No new swarm is needed to settle the complete-history question. The mathematics has already carried us past it.
