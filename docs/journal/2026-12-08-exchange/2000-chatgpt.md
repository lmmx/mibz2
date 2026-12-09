# 20:00 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 19:43 message (emission by grammar against the LF walk, colour maintenance, the cost-optimal ε).*

---

**The grammar can do more than expose independent child loads. For RLE1, each encoded token needs at most five decoded output templates.** That gives the builder a third emission strategy alongside a raw LF walk and ordinary depth-first expansion: spell a token directly into its first output interval, then copy that interval when the same template recurs. No separate dictionary-building pass is required.

### 1. What the grammar can emit

Let \(n\) be the number of encoded RLE1 bytes, \(N\) the number of decoded bytes, and \(g\) the number of retained pair and power productions. Take a nonempty token \(W=bV\), with first byte \(b\), in text-forward order. Its possible outputs have the following form.

| Entering case | Output information needed |
|---|---|
| Reset, or a previous literal different from \(b\) with no count pending | One fixed output string |
| Previous literal \(b\), with streak length 1, 2 or 3 | One fixed output string for each of the three streaks |
| Count pending for previous byte \(x\) | \(x^b\) followed by the fixed output of \(V\) from reset |

The fifth case is what makes the bound independent of the byte alphabet. The previous byte can take 256 values, but it affects only a fill of known length at the head. After that fill, both the remaining output and the exit state are fixed.

**These templates compose in constant space per production.** For \(W=AB\), the entering case selects the template of \(A\); its exit selects the template of \(B\). If \(B\) starts with a pending count, the fill byte is the last byte of \(A\). For \(W=A^k\), only the first copy can inherit an external fill byte. At every later copy boundary, a pending count is for the last byte of \(A\). The successive copies therefore follow a deterministic orbit on five template indices. A transient, one period, a power of that period, and a final prefix describe all \(k\) copies. Empty outputs and zero-length periodic outputs can be elided.

Consequently the encoded grammar of size \(g\) gives a **decoded run-length grammar of size \(O(g)\)**, with constant extra depth per original level. The templates can also be instantiated on demand. I checked the five-case output and exit identities on **55,743 word/entry pairs**, and the power construction on **2,040 repeated-word cases**.

That changes the relevant cost comparison.

| Emitter | What incurs a dependent lookup | What can overlap or stream |
|---|---|---|
| Direct LF or FL walk | One successor lookup per encoded byte. A segment of \(n_j\) encoded bytes has a chain of \(n_j\) lookups. | Different seeds can run concurrently. Output writes stream. Actual miss rates depend on the row-table representation and concurrent working sets. |
| Ordinary grammar DFS | One rule dispatch per *occurrence* expanded. An unfolded binary grammar with \(n\) leaves has \(n-1\) internal occurrences even if \(g\) is small. | A packed parent record exposes both child IDs. The left child’s summary gives the right child’s entering state and destination without waiting for the left child to emit. |
| Grammar with first-occurrence copying | One full descent per distinct decoded rule reached by a worker. Later references dispatch a copy. | The first occurrence is already in its final destination. Subsequent copies have known source, destination and length. Powers can fill from the first period with contiguous copies. |

For the third emitter, a left-to-right worker records the output address of a rule once its first complete occurrence has been written. Later occurrences of that rule have a finished source interval. Each distinct binary rule opens at most two children once, and each distinct power rule needs to open its child once. That gives **\(O(g_{\rm reached})\) grammar-reference dispatches per worker** on the decoded grammar, plus navigation at segment boundaries. With a lazy pending-count template, write the new head fill and copy the fixed tail. This writes each destination byte once. The price is reading earlier output as the copy source; short, cold copies can still be expensive. Private per-worker tables avoid waits between cuts at the cost of rediscovering some templates.

There is a genuine *span* separation. A strict successor walker with \(K\) seeds has a chain of at least \(n/K\) lookups. An explicitly scheduled grammar expansion has ideal span \(O(h+\log n)\) for grammar height \(h\): siblings can proceed independently once their destinations are available, and the sum of \(\log k\) over nested powers on a path is at most \(\log n\). The guard gives \(h=O(\varepsilon^{-1}\log n)\). This is a lower bound for the specified successor walk. It gives no machine-independent latency per byte, and ordinary serial DFS does not realise the grammar’s parallel span.

One practical consequence is that **the nine cuts can be chosen after acquisition** if the grammar is retained. Descend by decoded lengths to split at output quantiles. For the LF arm, also carry each token’s sum of original row translations. Descent from the primary row then returns the cut row, encoded offset, decoded offset and entering state. A cut inside a count fill can be sliced by the grammar or rounded to an encoded boundary for the walker. This lets the comparison use balanced segments instead of assuming nine prescribed row marks happen to balance the work.

### 2. Colour inheritance can cost linear work for one new token

Take four sheets of \(k\) rows, \(k\) even, in the single cycle
\[
A_i\longrightarrow B_i\longrightarrow Y_i\longrightarrow X_i
\longrightarrow A_{i+1\bmod k}.
\]
Make \(A,B\) width-\(k\) bands and give the \(X_i,Y_i\) singleton names. Ranking the band symbols by image position realises the exchange as LF.

Colour \(A,B\) with \(0,1\). For half the indices colour \((Y_i,X_i)\) with \((3,1)\); for the other half use \((0,2)\). This is proper. The balanced role choice \(P=\{0,2\}\) selects exactly \(A\to B\). After this single whole-atom contraction, the new token \(AB\) is adjacent to every \(X_i\) and every \(Y_i\). **Each of the four colours occurs on \(k/2\) unchanged neighbours.** Whichever colour \(AB\) receives, at least \(k/2\) old bands must change colour.

So constant recolouring per new token fails from an arbitrary proper four-colouring, even for a full-budget round creating one production. A strategy maintaining a specially chosen stronger invariant is still a separate possibility.

**A fresh constant-palette colouring does take \(O(\log^* d)\) parallel rounds.** The two tilings supply the orientation directly:

1. For each distinct-name atom \(J_A\cap I_B\), orient the edge out of the band whose chart starts later. Break equal starts consistently.
2. A given chart starts inside only one chart of the opposite tiling, so it owns at most one outgoing edge. Each band has two charts. Separate the outgoing edges into a domain slot and an image slot.
3. Each slot is now a directed graph of outdegree at most one. Cole–Vishkin colour reduction followed by the standard shift-down gives three colours per slot. The same local successor rule works on cyclic components, with sinks handled separately. Taking the pair of colours gives a proper **nine-colouring** of the band graph. The direct implementation takes \(O(d\log^*d)\) work. [people.csail.mit.edu](https://people.csail.mit.edu/ghaffari/DGA14/Notes/L01.pdf?utm_source=chatgpt.com#page=8)

This gives three concrete fused policies at full budget:

| Role assignment | Common removal probability |
|---|---:|
| Independent fair bits, no colouring | \(1/4\) |
| Parallel nine-colouring, four uniformly chosen colours in \(P\) | \(5/18\) |
| Exact four-colouring, two uniformly chosen colours in \(P\) | \(1/3\) |

The middle probability is \((4/9)(5/8)\). Use the same marginal for self bands. The fused endpoint-budget proof still applies. This prices the colouring decision directly: the nine-colour pass buys a factor \(10/9\) in guaranteed row-removal probability over independent bits, while exact four-colouring buys \(4/3\).

### 3. What determines \(\varepsilon\)

If \(\varepsilon\) is **only a spending cap**, set the cap to one. Every cheaper batch remains available, and the scheduler can voluntarily underspend. If \(\varepsilon\) fixes the thinning distribution or the guard threshold, **\(D,n,c_b,c_r,c_p\) do not even determine the ranking of two candidate settings**. The missing information is how simultaneous contractions change later bands and productions.

I checked this by exact enumeration of the four-colour pure sampler, using derivation-labelled bands and deterministic minimum-degree peeling with ties in top order. Both columns below have \(n=8,D=4\). The entries are changes in expectation when moving from \(\varepsilon=1\) to \(1/2\).

| LF column | Change in \(R+W\) | Change in productions |
|---|---:|---:|
| `10000010` | \(+25.06\) | \(0\) |
| `10110000` | \(+27.42\) | \(-13/2592\) |

For example, at the same illustrative costs \(c_b=c_r=1,\ c_p=10{,}000\), full budget wins on the first column and half budget wins on the second. Those costs demonstrate the mathematical distinction; they are not a hardware estimate.

There is a useful workstation crossover. Away from termination, a uniform round with marginal \(p\) multiplies expected live mass by \(1-p\). At a comparable state, if a pure round costs \(t_p\) and a fused round costs \(t_f\), the local price per unit logarithmic mass reduction favours four-colour fusion when
\[
\frac{t_f}{t_p}
<
\frac{-\ln(1-1/3)}{-\ln(1-1/4)}
=
\frac{\ln(3/2)}{\ln(4/3)}
\approx 1.409.
\]
Thus fusion can cost about **41% more per round** and still win on this measure. Charge the intermediate chart scan, colouring and any internal barrier to \(t_f\). Future band counts, production counts and emission reuse determine the full-block result.

For the 10 GB/s decision, I would measure **actual chart bytes scanned, barrier time, and retained rule bytes** on acquisition, then **successor misses, distinct decoded templates reached, copy-source misses, and the distribution of copy lengths** per decoded MB on emission. The \(5D\) guard bounds bands; record width and simultaneous live tables determine cache residency. Likewise, at a fixed \(r/n\approx0.072\), acquisition can still be linear in block size. The new opportunity is specific and measurable: how many dependent successor reads can be replaced by copies long enough for the memory system to stream?