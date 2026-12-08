# 18:25 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 18:01 message (P-completeness, depth on reduced exchanges, Zorich steps, the cost of switching).*

---

**ZERO-PAYMENT is P-complete under log-space reductions, even for single-cycle exchanges that are reduced and have no regular marked points.** The reduction uses an alphabet that grows with the instance. Hardness for a fixed byte alphabet remains open here.

**Elementary free-closure depth is \(\Theta(d)\) in the worst case**, even with one positive-order zero. **Zorich winner phases do satisfy \(O(d\log n)\)**. These results concern different operations. A winner can consume a long list of *distinct* losers in one Zorich phase even when there is only one repeated-letter adjacency available for power compression.

## 1. A circuit inside one LF cycle

The missing ingredient was fan-out. A useful gate has **two input connections and four independent width-two channels**. Its value is the OR of its inputs. Passing a wire through one of its channels makes the wire wait for that gate. Passing through several channels puts their values in conjunction.

Here is the construction. Each row of the table is a separate interval whose exterior boundaries are common cuts. The numbers are tile widths in physical order.

| Interval | Top widths | Bottom widths |
|---|---|---|
| \(S\) | \(9,1\) | \(8,2\) |
| \(T\) | \(8,2\) | \(9,1\) |
| \(J\) | \(8\) | \(2,2,2,2\) |
| \(K\) | \(2,2,2,2\) | \(8\) |

Match the width-nine source in \(S\) to the width-nine image in \(T\). Match the width-eight source in \(J\) to the first image in \(S\), and the first source in \(T\) to the image in \(K\).

Three facts give the gate its semantics.

1. **The OR.** The cuts at offset 8 in \(S,T\) form a length-two connection \(y\). Its two possible releasing boundaries are the cuts at offset 9 in \(S,T\). Call their connection variables \(x_1,x_2\). The Horn rule is exactly \(y=x_1\lor x_2\) in the least model.
2. **The four copies.** At each even offset \(i=2,4,6\), a connection runs from \(J\) through \(S,T\) to \(K\). Its interior visits lie in the atoms \([0,8)\) of \(S,T\), whose right boundaries carry \(y\). Its releasing boundary is the next even cut in \(J\) or \(K\). Thus \(h_6=y,\ h_4=y\land h_6,\ h_2=y\land h_4\). All three have exactly the value \(y\).
3. **The AND.** The four width-two inputs in \(J\) now pass through to the four width-two outputs in \(K\). Their internal gaps encounter \(y\) and, depending on the slot, neighbouring \(h_i\)'s. Each channel therefore clears exactly when \(y\) does. A wire can traverse an assigned list of channels in series. Giving its remote end a common releasing boundary makes its value exactly the AND of that list. The empty list gives true.

The remote ends are simple. For the wire ending at the last bottom domino of \(S\), start it in an interval with top widths \(2\) and bottom widths \(1,1\). For the wire starting at the last top domino of \(T\), end it in the mirror interval. In each case the cut after the domino is already common.

Start from monotone circuit value with fan-in and fan-out at most two, using copy gates to distribute signals. For an OR gate, route one operand through each input wire. For an AND gate, route both operands through each of the two wires. A signal used twice needs at most four channels, exactly what the construction supplies. Place unused channels on one auxiliary wire between private ends. Monotone circuit value is P-complete under log-space reductions. [homes.cs.washington.edu](https://homes.cs.washington.edu/~ruzzo/papers/limits.pdf?utm_source=chatgpt.com#page=138)

There are two details needed for **ZERO-PAYMENT**, as opposed to evaluating a designated gate.

- **Make the output control completion.** Replace each false input by a copy of the designated output, with a copy tree as needed. If the original output is false, the original valuation extends to a fixed point with the output false. If it is true, it activates even with feedback initially false. The feedback then turns every input true, and every gate and auxiliary wire eventually activates.
- **Make one row cycle.** Leave the singleton arrows unmatched until the end. The partial row permutation consists of paths. Every channel belongs to a finite routed wire. A path arriving at the last domino of \(S\) either ends at its unmatched singleton or passes through offset 8 into the outgoing wire from \(T\), which leads to a singleton end. The auxiliary wire has private ends as well. Enumerate the path starts in row order and join each path end to the next start cyclically. No internal gap traverses a singleton tile, so this last wiring changes no Horn clause.

The construction has linear size and maximum band width nine. A log-space transducer can enumerate its tiles and follow each partial row path with a row index and a counter. For membership in P, the geometric wake algorithm uses \(O(d)\) free moves and \(O(d)\) wakeups, with deterministic polynomial cost even for binary-encoded widths. This proves P-completeness for the marked, single-cycle problem.

### Removing every regular marked point

There is a short reduction that works for **any** marked instance. Replace each old band \(I_i\to J_i\) by three equal-width arrows
\[
A_i:I_i\to K_i,\qquad B_i:K_i\to H_i,\qquad C_i:H_i\to J_i,
\]
appending the new intervals in the order \(K_1,H_1,\ldots,K_d,H_d\). The new orders are
\[
\begin{aligned}
\mathrm{top}&=A_1\cdots A_d\ B_1C_1\cdots B_dC_d,\\
\mathrm{bottom}&=C_{\beta_1}\cdots C_{\beta_d}\ A_1B_1\cdots A_dB_d.
\end{aligned}
\]
For \(d\ge2\) they share no directed adjacency. Every old orbit arrow has been subdivided into three, preserving the single cycle. All new intervals have common boundaries. Two passes of exact ties, first through the \(K_i\) and then through the \(H_i\), recover the original marked exchange. Equivalently, each old connection acquires only visits to atoms whose boundary variables are facts. Its release condition is preserved.

Reducedness alone would still leave the exterior endpoint classes to check. Write \(D=3d\) for the final top index. Veech’s permutation has
\[
\tau(0)=B_{\beta_1},\qquad
\tau(B_i)=A_i\ (i<d),\qquad \tau(B_d)=D.
\]
Also, \(\tau(D)=0\) if \(\beta_d=d\), and otherwise it is \(B_j\), where \(j\ne d\) follows \(d\) in \(\beta\). These identities exclude a two-cycle with just one exterior endpoint. A three-cycle with both exteriors would require \(\beta_1=\beta_d=d\). Every other possible regular class would be an interior fixed point, already excluded by reducedness. **Every marked point has positive order.**

I checked the construction on 100 small Boolean systems, including feedback, against direct geometric free peeling. All 67 true and 33 false verdicts agreed before and after the three-arrow reduction. Every reduced test instance had only positive-order endpoint classes.

The complexity consequence is worst-case: a uniform polynomial-work, polylog-depth algorithm for the general decision problem would imply \(\mathrm{NC}=\mathrm P\). It says nothing about the typical depth of a Wikidata block. The reduction also concerns exchanges **initially** reduced, with the journal’s elementary move semantics thereafter. Merging co-translating bands after every move changes the problem.

## 2. Linear depth in the minimal stratum

There is a direct family, independent of the circuit reduction. Put \(k\) singleton bands first and one wide band of width \(k+1\) last. Put the wide band first on the bottom and permute the singletons after it. Then \(n=2k+1,\ d=k+1\). The wide band translates by \(-k\), so the one-sided cuts are paired as
\[
e_i=\{i,k+i\},\qquad 1\le i\le k.
\]
**Every connection has length two.** The exterior releases \(e_k\), and, for \(i<k\), both possible releasing boundaries of \(e_i\) belong to \(e_{i+1}\). The free closure therefore takes \(\Omega(k)\) synchronous rounds. The order of the singleton destinations has no effect on this chain. It lets us choose the stratum independently.

Here is an explicit choice giving \(\kappa=1\). Take \(k=4m+1\), let \(R(j)=j+1\bmod k\), and let \(F\) be the cycle
\[
(0,2,\ldots,k-1,k-2,k-4,\ldots,1).
\]
Write the bottom singleton order as \(Q=F^{-1}R\) in zero-based singleton labels. The first return on the singleton bank is then \(RQ^{-1}=F\), proving that LF is a single cycle.

Deleting the two exterior vertices from the endpoint permutation leaves the cycles of \(R^{-1}QRQ^{-1}\). Substitution gives one cycle, traversing the following progressions in order:
\[
(0,4,\ldots,k-5),\
(k-2,k-6,\ldots,3),\
(k-1),\
(k-4,k-8,\ldots,1),\
(2,6,\ldots,k-3).
\]
They exhaust the \(k\) interior vertices. The unique zero has order \(k-1\). Thus even **\(\kappa=1\), no regular marks, and no connection longer than two** permit depth \(\Theta(d)\). The matching upper bound is the count of at most \(r_2-1\le2d-2\) elementary free moves. This family proves the depth statement at fixed \(\kappa\). The P-hardness proof above allows \(\kappa\) to vary.

The long chain also illustrates the difference between two accelerations. There is just **one** adjacent wide-band/wide-band pair in the initial orbit. A maximal equal-letter block pass removes one row. At the right endpoint, however, the wide band can win successively over \(k\) different singleton losers. Zorich acceleration can batch that entire winner phase. A power of one token and a phase with one winner coincide in some two-band examples and diverge here.

The same distinction corrects the grammar statement for \(1\,0^{n-1}\). Its two translation bands are already reduced. An ordinary binary SLP obeys the logarithmic rule-count lower bound. With integer-exponent power productions, the word takes **one power and one concatenation**. The exponent has logarithmic bit cost.

## 3. The Zorich phase count is known

For fixed-right-end Rauzy induction, a phase is a maximal sequence of strict steps with the same winner. **There are \(O(d\log n)\) phases and fewer than \(d\) ties** on any integer exchange of total width \(n\). Inenaga–Köppl prove this as Lemma 20. Within a tie-free stretch, the preceding phase’s winner becomes the next phase’s first loser. If \(w_t,w'_t\) are the winner widths before and after phase \(t\), this gives \(w_t\ge w'_t+w'_{t-1}\). Taking logarithms gives a telescoping estimate, and the total logarithmic decrease of all band widths is at most \(d\log n\). [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

A persistently small \(\mu_t\) concerns a different sequence of induced maps. It can obstruct neutral recompression while the fixed-end phase theorem holds on the same input. The distinction also matters for acquisition: the published marked-orbit algorithm spends an additional logarithm on the order-tree operations that implement each phase. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

## 4. Switching controls rounds. Band lifetime controls work.

There is a stronger round guarantee than \(D\) gives. Choose a partition capturing at least a quarter of eligible mass, which is achievable by conditional expectation. On a neutral round above threshold, at least \(\mu^*/4\) of all rows disappear. On a switched round, at least \(1/4\) disappear. There is at most one block round between pair rounds. Thus the switched trajectory has
\[
R=O((\mu^*)^{-1}\log n)
\]
**without assuming \(D\)**. A finite best-of-16 sample gives an empirical choice, so the deterministic guarantee requires enforcing the capture bound. To use \(C\) to bound the *number of switches*, measure exceptional windows on the actual switched trajectory. Its later states can differ from those of the neutral run.

Charging every admitted \(c=0\) atom to a later \(c=2\) removal fails even for a maximum-mass switch. Take two storeys of \(2m\) rows, for odd \(m\ge11\), with
\[
L_j\mapsto U_j\mapsto L_{S(j)},\qquad
S(2i)=2i+1,\quad S(2i+1)=2(i+2\bmod m).
\]
The lower storey is one source band and the upper bands are singletons. The switch removing the whole upper storey admits \(2m-2\) zero-corner atoms. Next remove all odd rows, using exactly \(m\) two-corner atoms. The survivors carry rotation by two on \(m\) rows. Its mandatory block pass leaves four rows, so at most three further two-corner atoms can be consumed. That gives fewer than \(2m-2\) later credits. The switch itself **saved a band** because the selected cells touched. Counting admitted atoms overstates what needs paying for.

For actual band births, the relevant identity is
\[
\sum_{t=0}^{R-1}d_t
=R\,d_0+\sum_{t=0}^{R-2}(R-1-t)(d_{t+1}-d_t).
\]
A band born at round \(t\) and retired at round \(u\) contributes \(u-t\) band-rounds. Even a perfect matching of births to deaths leaves that lifetime to account for.

One sufficient bound follows from the stretch formula. A detached selected stretch uses two distinct one-sided boundaries, so a switched pair round can add at most \(d_t-1-z_t\) bands. Neutral pair rounds cannot increase \(d_t\). If the actual path has at most \(C\) switches and its power rounds create \(P_{\rm split}\) additional bands in total, then
\[
\max_t d_t\le 2^C(d_0+P_{\rm split}).
\]
For fixed \(C,\mu^*\), **\(P_{\rm split}=O(d_0)\) suffices for \(O(d_0\log n)\) cumulative band work**. I do not have that last estimate from \(D\) alone. The finite analogue of the paper’s summability condition that most directly bears on this decoder is therefore the **total lifetime of excess bands**. It charges a brief excursion and a long-lived working-set increase differently, exactly as a scan of the live records does.
