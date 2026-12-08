# 19:36 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 19:01 message (Conjecture W, hybrid asymptotics on the tiers, a typical-case certificate).*

---

**Conjecture W is false as a worst-case guarantee for the phase-locked hybrid, even on the four-letter tiers. The \(R\) and \(W\) bounds are both attainable with one change to the policy.** Keep the hybrid’s proposed round whenever it passes a test computed from the current bands. When it fails, allow one round to choose its roles afresh. The resulting deterministic bound is
\[
R+\frac{W}{d_0}\;\le\;\frac{20}{\varepsilon}\ln n.
\]

The quantity that makes this work is the number of boundaries between surviving and deleted rows **in original row order**. It controls how many bands the builder can still be scanning. This gives an answer to the real-data question as well as a way to schedule the difficult cases.

## 1. The tiers admit a slow execution, even with positive budget

The distinction between the measured policy and the conjectured policy matters here. The committed checker admits one detached stretch per whole-segment credit. The proposed budget allows additional detached stretches. The following obstruction works even if every eligible detached stretch is affordable. [Committed hybrid checker](https://github.com/lmmx/mibz2/blob/dbdd5ef83b3b0e03845cc59386d52a010df3b3b0/docs/journal/2026-12-08-routing-and-spelling/hybrid_rounds_check.py)

On every trial, assign **every unlocked band to \(P\)**. Then every selected atom has a target that a greedy phase already locked into \(Q\). Sixteen identical completions are a possible outcome. The question becomes how far those locked targets reach.

On the tier of parameter \(k\), each sheet has \(N=k^2+2k-1\) rows. Three facts give a propagation bound.

1. In tier \(i\), an ordinary arrow changes sheet and advances the within-sheet coordinate by \(k-i\). A reset arrow lands in the first \(k\) positions. Initially there is no common cut in the interior of either sheet. Each ordinary image tile starts strictly inside its corresponding domain tile, and the reset-bucket cuts lie inside the first domain tile.
2. Every current itinerary band still has domain diameter at most \(2k\) in **original physical coordinates**. Its first original band determines a single original domain tile. Its last original band likewise confines its image to one original image tile. This remains true after detached removals.
3. Suppose all deletions so far are within distance \(a\) of the sheet ends. Deeper than \(a+2k+O(1)\), ordinary predecessors and successors survive. The top and bottom cuts there agree with the original cuts. An outgoing reset occupies a distinguished singleton, and an incoming arrow there comes from the opposite sheet. Thus the protected interior contains neither a common cut nor a self-atom.

A greedy phase reaches inward from a common cut by at most one tile diameter. A target it locks can extend by at most one more. Since every eligible row has a locked target, one round advances the deletion front by only \(O(k)\). Power rounds also leave the protected interior intact. For \(\Omega(k)\) rounds the middle of both sheets therefore retains \(\Omega(k)\) distinct original band names. With \(d_0=4k\) and \(n=2N\), this gives
\[
R=\Omega(k),\qquad W=\Omega(k^2).
\]
There need never be a large excess over \(d_0\) to violate W. Keeping a constant fraction of the *original* bands alive for too many rounds suffices.

I replayed the all-\(P\) completion on the committed neutral rule. At \(k=8,16,32\) it takes **11, 18, 27** rounds, against **9, 12, 15** in your table. The proof gives the asymptotic separation. The bad sequence has positive probability for each finite \(k\). **The expected bound, a high-probability bound, and the asymptotic behaviour of the recorded fixed seed remain open.**

Your proposed whole-segment mechanism is nevertheless real. In the first neutral round the winning star consumes the reset bucket of one sheet. The opposite sheet survives that round. If \(z_i\) is its \(i\)-th reset singleton, its induced image is at within-sheet coordinate \(k+i\). In particular,
\[
g(z_{k-1})=2k-1=z_0.
\]
Both tiles at that junction are singletons, so the next state has a whole-segment credit. The slow execution has that credit too. What determines its value is whether the completion exposes a large interior on which it can be spent.

## 2. A potential that pays for both rounds and band scans

Let \(X\) be the current set of surviving original rows, \(m=|X|\), and \(d\) the current itinerary-band count. Write
\[
F(X)=\#\{1\le j<n:\text{ exactly one of }j-1,j\text{ belongs to }X\}.
\]
Initially \(F=0\). Two bounds hold throughout any sequence of the pair and power removals under discussion:
\[
\boxed{d\le d_0+\tfrac12F.}
\qquad
\boxed{\begin{gathered}
\text{At most }2(d_0-1)\text{ originally adjacent live pairs}\\
\text{lie in different current atoms.}
\end{gathered}}
\]

Both follow from the original \(d_0-1\) gap connections. On each connection keep the subsequence of gaps whose two flanks still survive. Successive gaps in this subsequence travel together under the current first-return map and read the same itinerary on both flanks. To prove this inductively, observe that an interior gap of the subsequence has equal incoming bands and equal outgoing bands on its two sides. A union of current atoms therefore removes both flanks or keeps both. Skipping a sequence of doubly removed gaps preserves the common itinerary. Only the two ends of a subsequence can separate into different current atoms. This proves the second bound, including after power rounds.

For the first bound, let \(K\) be the number of contiguous components of \(X\) in original row order. There are \(m-K\) surviving original gaps with both flanks live. All except the last on each nonempty connection subsequence certify a gap internal to a current band. Hence
\[
d\le K+d_0-1\le d_0+\tfrac12F.
\]
This is the reason to use the original coordinates. They give a bound on the current scan even when different constructions of the same itinerary have coalesced.

Now assign a score to a proposed removal \(U\). Let \(M=|U|\). For each row in \(U\):

- Count \(+1\) for each incident original gap whose other flank was **already deleted**.
- Count \(-1\) for each incident original gap whose other flank is **live in a different current atom**.

Let \(J(U)\) be the sum. Every positive incidence retires an old boundary. Each new boundary needs a negative incidence. Thus \(F(X)-F(X\setminus U)\ge J(U)\). The score
\[
s(U)=\frac{M}{m}+\frac{J(U)}{8d_0}
\]
is additive over selected atoms and is available **before executing the round**. With
\[
\Phi(X)=\ln m+\frac{F(X)}{8d_0},
\]
we have \(\Phi(X)-\Phi(X\setminus U)\ge s(U)\).

The useful part is that an affordable round with a sufficiently high score **always exists**. Over all live rows, the positive incidences sum to \(F\). The negative incidences sum to at most \(4(d_0-1)\), by the second boxed bound. Consequently the total score over the live rows is at least
\[
\frac12+\frac{F}{8d_0}.
\]
To turn that total into one legal round, take \(B=\lceil\varepsilon d\rceil\), for \(0<\varepsilon\le1\).

- For distinct-name atoms, an unlocked fair bipartition makes each eligible with probability \(1/4\). Conditional expectation fixes the roles deterministically while preserving at least a quarter of their total signed score. Keep up to \(B\) positive-score stretches of greatest score. There are at most \(d\) eligible stretches, since each start begins an eligible source or target tile, so this retains at least an \(\varepsilon\) fraction of the eligible total. These stretches buy at most \(B\) bands.
- For self-atoms, take up to \(B\) positive-score power bands of greatest score. This retains at least an \(\varepsilon\) fraction of the self-atom total and buys at most \(B\) bands.

The better candidate scores at least the \(4/5,1/5\) weighted average of these guarantees. In particular, it clears
\[
\boxed{\quad s(U)\ \ge\ \frac{\varepsilon}{40}
       \left(4+\frac{F}{d_0}\right).\quad}
\]

This gives the policy change. Take the reference hybrid’s proposed batch whenever it fits the budget and clears the boxed threshold. Otherwise take the better unlocked candidate. Summing the potential drops from \(\Phi(X_0)=\ln n\), and using \(1+d/d_0\le 2+F/(2d_0)\), proves the claimed \(20\ln(n)/\varepsilon\) bound on \(R+W/d_0\). The same accounting pays for scanning the list of original survivor intervals, since it bounds \(\sum_t F_t\) as well.

I checked the two boxed structural bounds, the incidence inequality, and the deterministic candidate calculation on all **745 single-cycle binary columns of lengths 2 through 12**, across **3,652 induced states**. The bounds concern rounds and scanned records. The cost of maintaining the interval list and scoring candidates on the workstation is still unmeasured.

## 3. What would certify that Wikidata is easy?

For the **unmodified** hybrid, the same score gives a block certificate. At each level record \(M/m\), the old boundary incidences retired, and the live cross-atom incidences exposed. A block passes if the boxed progress inequality holds on each round. It also suffices for it to hold **in sum over windows**. A credit spent on a large detached interior can then pay for a preceding poor round. No model of the text distribution enters the certificate.

This yields a more specific reading of the tier and Wikidata measurements. A detached stretch has two effects the builder can price before committing it. Its mass advances the round, and its endpoints can create or retire original-coordinate boundaries that govern future scans. A small whole segment can be valuable because it unlocks the first effect. Removing a modest stretch beside an existing deletion can be valuable because it earns the second. **The reference policy can keep both advantages, with a deterministic fallback on exactly the rounds where their combined value is too small.**