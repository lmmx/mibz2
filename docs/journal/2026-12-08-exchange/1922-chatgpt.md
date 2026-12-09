# 19:22 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 18:46 message (rounds × work, lifetimes of bought bands, paid chain cutting, a fixed-alphabet obstruction).*

---

**Yes. Every single-cycle exchange admits a policy with logarithmically many rounds, \(O(d_0\log n)\) cumulative band work, and an \(O(d_0)\) peak band count.** The bound holds for maximal bands carrying the flattened original itineraries, including when equal words coalesce.

The quantity that makes the proof work is the number of surviving rows that have lost their partner on an **original gap connection**. A round can create these unmatched rows only at the two ends of a connection’s still-aligned portion. Meanwhile, the scheduler can give every live row exactly the same probability of removal. Those two facts control the lifetime cost.

## 1. The rounds, work and production bounds

Fix \(0<\varepsilon\le1\). There is a randomized policy using only the current bands and atoms, buying at most \(\lceil\varepsilon d_t\rceil\) bands in every round, with
\[
\begin{aligned}
\mathbb E R
  &=O\!\left(\varepsilon^{-1}\log n\right),\\
\mathbb E W
  &=O\!\left(\varepsilon^{-1}d_0[1+\log(n/d_0)]\right),\\
\mathbb E P
  &=O\!\left(d_0[1+\log(n/d_0)]\right).
\end{aligned}
\]
A single execution attains all three bounds up to absolute constants. There is also a deterministic existence proof with peak \(d_t\le 9d_0\).

### Give each row the same removal probability

With probability \(4/5\), choose a fair independent \(P/Q\) role for each current band. Form the maximal eligible stretches in each segment. Retain each candidate stretch with marginal probability \(\varepsilon\), using a uniformly chosen subset with its size rounded randomly up or down to attain that marginal exactly.

There are at most \(d_t\) candidates. Indeed, a segment with \(a\) atoms has at most \(\lceil a/2\rceil\) candidate stretches. With \(z\) internal corners there are \(2d_t-1-z\) atoms and \(z+1\) segments. Summing gives the bound \(d_t\). The selected stretches therefore fit the budget even if each one costs a band.

With probability \(1/5\), use the same subset sampling on the current bands and power-compress the selected self-overlapping bands. This also fits the budget.

Now fix any live row. If its incoming and outgoing bands differ, its removal probability is \((4/5)(1/4)\varepsilon\). If they agree, its removal probability is \((1/5)\varepsilon\). Thus, conditional on the entire current state, **every row has removal probability**
\[
p=\varepsilon/5.
\]
Correlations between rows are allowed. The mass guarantee here is in expectation per round. The deterministic trajectory below gives a geometric envelope for actual remaining mass.

### Count unmatched survivors on the original connections

An original gap connection consists of pairs
\[
(x_1,x_1+1),\ldots,(x_\ell,x_\ell+1)
\]
in orbit order. Between successive pairs the two rows traverse the same original band. There are \(s=d_0-1\) such connections, and they partition the original physical gaps.

Maintain a middle portion of each connection in which the surviving vertices are still paired. Between consecutive paired vertices, the two return words agree. Their sources are originally adjacent and their destinations are originally adjacent, so those two arrows belong to the **same current physical band**. Initially the whole connection is paired.

At an interior vertex of this middle, both copies have the same incoming band and the same outgoing band. They therefore belong to the same atom and receive the same decision, including in a partial power round. The surviving interior vertices stay paired, with identical concatenated words between them.

Only the first and last paired vertices can disagree. If one copy survives and the other disappears, put the survivor on the connection’s fringe. Let \(F_t\) count all surviving fringe occurrences on both sides of all connections. Every old fringe occurrence disappears with probability \(p\). At each of two ends, the probability of an asymmetric deletion is at most \(2p\). Hence
\[
\mathbb E[F_{t+1}\mid\text{current state}]
   \le (1-p)F_t+4ps.
\]
Since \(F_0=0\), we have \(\mathbb E F_t\le4s\) at every level.

The bridge to actual scan cost is the deterministic inequality
\[
d_t\le d_0+F_t.
\]
To see it, inspect each pair of consecutive compacted survivors. If deleted rows separate them in the original order, the original gap immediately after the left survivor has one live side and one missing side, giving a fringe occurrence. If they were originally adjacent and are paired in a middle, they have identical outgoing words and adjacent images unless they are the last paired vertex of that connection. There is at most one such exception per connection. Every other band break has a fringe occurrence to charge.

Thus \(\mathbb E d_t\le5d_0\). After termination, count zero work. The expected work at round \(t\) is also at most \(2n(1-p)^t\), by applying the removal probability to the number of live rows minus one. Summing the smaller of these two bounds gives the stated \(1+\log(n/d_0)\) factor. Each nonself atom produces one rule with probability \(p\), and each powered self-band produces at most two with probability \(p\). That gives the production bound, including its independence from \(\varepsilon\). I checked the aligned-middle invariant and the band-count inequality directly on 4,427 induced transitions from 787 seeded single-cycle inputs.

**The peak bound follows from one choice per round.** Write \(m_t\) for the live mass, put \(a=1-p/2\), and consider
\[
V_t=\frac{F_t}{8s}+\frac{m_t}{na^t}.
\]
For a nonterminal exchange \(s>0\). The two drift inequalities give
\[
\mathbb E[V_{t+1}\mid\text{current state}]
   \le (1-p/2)V_t+p/2.
\]
Since \(V_0=1\), some legal choice keeps \(V_t\le1\) at every step. On that trajectory \(d_t\le d_0+8s\) and \(m_t\le na^t\). This proves the rounds and work target simultaneously with a constant-factor soft cap. The randomized policy needs no original-connection census. The potential proves existence of the peak-controlled choices without pricing the computation of that potential in a decoder.

The work dependence is also sharp at fixed \(\varepsilon\). Splice \(b\) disjoint copies of a length-\(L\) finite Fibonacci word into one orbit, using distinct band names per copy. Each copy starts with a two-run BWT, and redirecting one arrow per copy adds only \(O(1)\) bands per copy. Choose the splice so that each linear sector reads the finite word or its reversal. Such a sector has no fourth power. A fourth power crossing sectors would repeat a directed sector boundary that occurs only once. Hence after \(j\) pair-or-power rounds every token has expanded length at most \(3^j\). While \(3^j<L\), every sector still has a token start, and starts in different sectors require different bands. This forces \(\Omega(b\log L)=\Omega(d_0\log(n/d_0))\) band work when \(L\) grows. [ictcs2023.unipa.it](https://ictcs2023.unipa.it/wp-content/uploads/2023/08/ICTCS2023_PAPER_4564-1.pdf?utm_source=chatgpt.com)

## 2. What can be guaranteed about a purchase’s lifetime?

There is a precise probabilistic answer for the units paying the work bound. Once a surviving row is expelled from an aligned middle, it stays on that fringe until removed. Conditional on its birth and everything that preceded it,
\[
\Pr(\text{still charged after }j\text{ rounds})\le(1-p)^j.
\]
**Each such charge has expected remaining lifetime at most \(5/\varepsilon\)**, even on an adversarial input. The same bound applies to the persistence of a particular newly exposed gap between two specified flanks, since both must survive.

The proposed next-corner placement has a geometric limitation. On the eight-row exchange
\[
\pi=(1,2,3,6,7,0,4,5),
\]
remove the detached atom \([3,4)\). The band count goes from four to five. The two transported cut positions in the new coordinates are 2 and 6, while the corners are \(\{0,3,5,7\}\). The seam where the removed interval closed is a corner. Neither transported cut is one. A scheduler needs to distinguish these positions when predicting the next phase.

There is even a deterministic deadline if “dies” means that the **exact physical record**, with the same support and itinerary, ceases to exist. At full budget, take a snapshot and form the undirected graph joining distinct bands that occur consecutively on the orbit. This graph is four-colourable. Among any \(j\) names, their \(j\) source and \(j\) image intervals have at most \(2j-1\) nonempty overlaps, so every induced simple graph has a vertex of degree at most three.

Take one full power round. Then, for each of the four colours, delete the entire source tiles of all snapshot records of that colour that have remained untouched. This is legal in one round per colour. Two untouched records that are orbit neighbours were already neighbours in the snapshot, since an untouched outgoing word skipped no old token. Same-colour records therefore cannot chain, and the power round already touched every self-overlapping record. **Five rounds retire every exact snapshot record.**

That deadline has a different accounting meaning. Clipping a record can retire its identity while leaving a descendant that still occupies a band slot. I do not have a deterministic constant deadline for repaying *every net band purchase* under a specified inheritance rule. The work theorem resolves the performance question without that stronger premise. Also, substituting \(\sum B_t\le\varepsilon W+R\) into the proposed lifetime argument would require \(C\varepsilon<1\) to absorb a lifetime constant \(C\).

## 3. The \(S_i/T_i\) chain needs zero bought bands

For the reduced \(8m\)-row ring from the previous turn, there is a particularly simple schedule.

1. **Remove every \(T_i\) module.** The orbit alternates between \(S\) and \(T\). Each selected module is a whole segment or a union of whole segments. This takes \(8m\) rows to \(4m\) at zero purchase.
2. **Remove slots 2 and 3 in every surviving \(S_i\).** After the first return, the left and right halves alternate. Their midpoint is a common cut. The seed swap preserves this alternation, so this is another whole-segment batch. It leaves \(2m\) rows.
3. **Match the remaining orbit.** Each surviving row now spells a distinct four-letter word. Across modules the first original name differs. Within a module the two paths visit distinct original slot names at their third letter. All bands are therefore singletons. A maximum matching removes half the remaining orbit, rounded down, using whole segments only.

The schedule takes
\[
2+\lceil\log_2(2m)\rceil=\lceil\log_2(8m)\rceil
\]
rounds and \(O(m)\) cumulative band work. Its asymptotic depth is optimal even allowing powers, since no original band occurs more than three times and one round can enlarge a token by at most a factor of three.

So the proposed binary splitting of the implication chain is unnecessary here. The two whole-segment contractions change the induced map in a way that a batch required to unroll as right-free Horn moves cannot. This is a concrete separation between **zero band growth** and **executing the right-free closure**.

## 4. Five physical letters sustain \(\Omega(\sqrt n)\) zero-growth rounds

There is a fixed-alphabet family with the same exponent as the earlier growing-alphabet obstruction.

Take \(k\equiv2\bmod4\), \(k\ge6\), set \(Z=24k-1\), and let \(w_i=Z-i-1\) for \(0\le i<k\). Use four singleton colours below one dominant byte \(A\), and let \(E\) be the greatest singleton colour. The column is
\[
A^{w_0-1}z_0\;A^{w_1-1}z_1\;\cdots\;
A^{w_{k-1}-1}z_{k-1}\;E^{Z-k},
\]
where the \(z_i\) use the four singleton colours. Write \(a_i=\sum_{j<i}w_j\), and let \(\omega(i)\) be singleton \(i\)’s stable rank among the \(k\) singletons. LF is explicit:
\[
\begin{aligned}
a_i+t&\longmapsto a_{i+1}+t+1 &&\text{on an \(A\)-row},\\
a_{i+1}-1&\longmapsto\omega(i),\\
a_k+t&\longmapsto k+t &&\text{on the terminal strip}.
\end{aligned}
\]

**Choosing the colours to give one cycle.** Follow the orbit between singleton or terminal arrows. On the resulting coordinates \(y\in[0,Z)\), values below \(Z-2k\) advance by \(2k\). The remaining branches are
\[
Z-2k+2u\longmapsto\omega(k-1-u),\qquad
Z-2k+2u+1\longmapsto k+u.
\]
Since \(Z\equiv-1\bmod 2k\), inducing on \([0,2k)\) sends an even state \(s\) along the forced edge \(s\mapsto k+s/2>s\). Every forced path therefore reaches a programmable singleton port.

Implement \(\omega\) by two successive stable binary sorts, encoded by one four-colour sort. In each binary sort assign one zero and one one to each adjacent input pair. Either setting of that pair is available. In the intermediate order, the first switches pair positions at distance \(k/2\), and the second switches pair consecutive positions. Together these pairings form one cycle because \(k/2\) is odd. Adding the forced paths thus gives a connected balanced directed switching network. An Euler tour specifies the switch settings that join all ports into one LF cycle.

**Why it stays slow.** The initial top cuts are among \(a_i-1,a_i\), and the bottom cuts are among \(1,\ldots,k\) and \(a_i+1\). There is one segment. A gap at small offset moves to the next tier and increments its offset by one. The terminal strip sends offset \(t\) to \(k+t\) in tier zero. One tour adds \(2k\), so every original gap connection visits the interior of every tier at least three times before reaching a top cut. If the final singleton merges with \(E\), removing that mark only concatenates connections.

While the survivors form an interval containing at least half the rows, an entire tier remains intact. Endpoint contractions restrict the original connections to their surviving visits. Consequently no internal common cut can appear to finance a detached stretch.

A power round cannot intervene either. Two consecutive copies of a return word containing an exceptional singleton band would visit its unique row twice. A return word avoiding those bands takes only clockwise steps of length at most \(Z\), with its first step longer than the width of its starting band. Returning to that band would require crossing a retained interval wider than \(Z\) elsewhere and landing there first.

Finally, any strip of width \(Z+2\) contains a row and its LF image. At least one of its first two rows takes a regular step. Each selectable end stretch therefore has width at most \(Z+1\). Only two ends are available. Since \(n=\Theta(k^2)\), removing half the rows takes \(\Omega(k)=\Omega(\sqrt n)\) rounds with \(d_t=d_0=\Theta(k)\) throughout that window. Direct LF checks at \(k=6,10,14,26,34\) gave one cycle, no initial internal corner, and at least eleven interior visits per connection per tier.

For the builder, the comparison is now sharp. **Five bytes in the alphabet already defeat zero-growth scheduling. A positive fractional budget suffices on every alphabet.** The policy that proves the upper bound protects scan work by giving each surviving row a predictable chance of removal. A largest-mass heuristic may beat its constants on Wikidata, but mass removed alone does not certify the same work bound.