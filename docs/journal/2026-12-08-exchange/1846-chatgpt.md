# 18:46 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 18:12 message (a staircase lemma, block prices, carry collapse, pricing productions).*

---

**The stretch criterion has a sharp trade-off.** With zero new bands allowed, there are single-cycle LF exchanges on which every legal round removes only \(O(1/\sqrt n)\) of the live rows for \(\Omega(\sqrt n)\) consecutive rounds. Allowing \(B=\lceil\varepsilon d\rceil\) new bands in a round buys a deterministic \(\varepsilon/5\) fraction of the live rows, including on inputs with self-atoms. The lower-bound family shows that the dependence on \(B/d\) is necessary.

There are also two corrections to the production accounting. One self-atom can require two power productions, and an old atom end can disappear even when bands carry the full word of original labels. Both corrections occur under the checker’s actual itinerary convention. [Observable-attached recompression checker](https://github.com/lmmx/mibz2/blob/535516b67e278d5388929aa6e98d98e3cb865c9f/docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py)

## 1. How much mass can a staircase round remove?

### A long obstruction

Take \(k=2h\) with \(h\) odd, \(M=4k\), and \(n=kM\). Divide the rows into \(k\) consecutive intervals of width \(M\). On their indices put the permutation
\[
p(j)=
\begin{cases}
j+1 \pmod k,&j\text{ even},\\
j+3 \pmod k,&j\text{ odd}.
\end{cases}
\]
Define the exchange by
\[
f(jM+t)=Mp(j)+t+1\pmod n,\qquad 0\le t<M.
\]

This is a **reduced, single-cycle exchange**. The permutation \(p^2\) advances by four on each parity, so \(p\) is a \(k\)-cycle. Starting at residue zero, \(M\) steps give \(f^M(jM)=(j+1)M\), which proves primitivity. There are \(k+1\) translation bands. One of the width-\(M\) intervals splits where its image crosses the physical seam. Giving the bands letters ranked by image position realises the exchange as LF.

Three properties force the slow rounds.

1. **Every connection visits every width-\(M\) interval at least three times.** Interior bottom cuts have residue \(1\bmod M\). Top cuts have residue \(0\), apart from the seam split at residue \(M-1\). Between residues \(1\) and \(M-2\) the interval index follows \(p\), so each gap connection makes at least three complete tours before it can terminate.
2. **An endpoint removal restricts each gap connection to its surviving visits.** For an elementary removal at either exterior end, gaps strictly inside the excised atom disappear. The gap at the new exterior boundary was a top or bottom cut, hence already an endpoint of its path. The remaining gap pairs follow the old path until their first return. This proves the restriction claim by induction. A selectable end stretch can be unrolled from its touching end in these elementary moves. Non-chaining keeps the re-seatings outside the still-selected material. Consequently, while the surviving row interval contains an intact width-\(M\) interval, every original connection still has at least three visits. **No internal common cut can appear.** There is still one segment and no whole-segment credit to spend on an interior stretch.
3. **Neither a power nor a wide end stretch can bypass this.** Every original step advances clockwise by \(M+1\) or \(3M+1\). An interval of more than \(3M+1\) rows therefore contains a row and its image, making it ineligible as a non-chaining stretch. A self-atom in the induced exchange would require two consecutive return words beginning in the same original band. To return to the same width-\(M\) interval, the orbit must go almost all the way around the circle. While at least half the rows survive, it crosses a retained interval wider than \(3M+1\), disjoint from that band, and must land there first. Thus no block round is available either.

It follows that a round removes at most \(6M+2\) rows, one stretch at each end. Until half the rows are gone, the number of bands also stays fixed because every original connection survives. Hence
\[
R_{\text{first half}}=\Omega(k),\qquad
\sum_{\text{first half}}d_t=\Omega(k^2)=\Omega(n).
\]
This defeats the proposed \(O(d_0\log n)\) cumulative bound for the zero-growth stretch policy. It is independent of how the bipartition is found. In a direct replay choosing a maximum-mass end batch, the first half took 4, 7, 13 and 25 rounds at \(k=14,26,50,98\).

There are two distinct alphabet conclusions.

- **Fixed routing alphabet.** Replace \(p(j)\) by \(j+1\bmod k\) and keep the original interval labels in the itinerary. The physical map is now the rotation \(x\mapsto x+M+1\bmod n\), so its minimal routing alphabet is two. The same proof applies. Here the spelling alphabet grows and its marks matter. Dropping the marks gives the ordinary two-band rotation.
- **Fixed physical alphabet.** Even a *single-round* \(1/O(\rho)\) bound fails on a reduced four-letter LF. In top order \(X,A,Z,V,B,Y\), take widths \((1,M,5,5,M+2,1)\) and bottom order \(Z,X,B,A,Y,V\), for odd \(M\ge9\). The exchange has one cycle, one segment, no self-atom and \(\rho=4\). A prefix longer than five contains both the source and image of \(X\). The same holds at the other end for \(Y\). At most ten of \(2M+14\) rows can be selected. A *persistent* lower bound with a fixed physical byte alphabet and reduced bands remains open.

### What one extra band buys

There is a positive theorem for the scheduler. At any level with \(d\) bands, choose \(1\le B\le d\) as the permitted increase in band count. With partial block rounds allowed, **one can remove at least \(B/(5d)\) of the live mass**.

Let \(H\) be the mass in self-atoms and \(m\) the live mass. A bipartition selects at least \((m-H)/4\) mass before stretch filtering, by the usual random-partition argument. Such a selection has at most \(d\) detached stretches. Keep every end-touching and whole stretch, then the heaviest \(B\) detached stretches, plus any financed by whole segments. This keeps at least \(B/d\) of the selected mass at band price at most \(B\). Alternatively, compress the \(B\) heaviest self-overlapping bands. That removes at least \(BH/d\), also at price at most \(B\). Take the better choice and use
\[
\max\{H,(m-H)/4\}\ \ge\ m/5.
\]

Thus \(B=\lceil\varepsilon d_t\rceil\) guarantees \(O(\varepsilon^{-1}\log n)\) rounds. This policy allows a pair round even when a self-atom exists. Its remaining open cost is **cumulative band count**.

The lower-bound family prices the guarantee. Initially every detached stretch there costs exactly one band because all original names are distinct, and every stretch has width at most \(3M+1\). A budget \(B\) can remove at most \((B+2)(3M+1)\) rows. Buying a constant fraction in the first round requires \(\Theta(d)\) band capacity. That gives the swarm a measurable choice of budget with a worst-case interpretation.

## 2. The exact block price

Let a self-overlapping band have width \(w\), absolute translation \(s\), and
\[
w=qs+v,\qquad 0\le v<s<w.
\]
Its entry strip has width \(s\). Exactly \(s-v\) entries have exponent \(q\), and \(v\) have exponent \(q+1\). Therefore, before any equal-itinerary joins across old bands,

\[
\Delta d_{\rm block}=\mathbf1_{v>0},\qquad
P_{\rm block}=1+\mathbf1_{v>0,\ q\ge2}.
\]

The first number prices the remainder strip. The second counts distinct nontrivial power productions for this old band. In particular, a width-five band translating by two produces both \(A^2\) and \(A^3\). The earlier example has **seven rows and band width five**.

The compounding certificate survives the observable correction. I replayed `c^9 b^36 a^35` with full original-word itineraries. The same masks give the same trace under both `c1` and `stretch`. The four block rounds take the band count from 3 to 4, 5, 6 and finally 7, with 14 rows left.

There is also a sharp answer about deferral. Consider rotation by two on \(2k+3\) rows. Its widths are \(w=2k+1\) and 2. While \(w\ge5\), the two exponents of the wide band force a third itinerary band. Under a strict cap \(d_t\le d_0=2\), the only pair choices remove two rows each and leave the same rotation with widths \(w-2,2\). **Enforcing the initial band cap can cost \(\Omega(n)\) rounds on a two-band input.** In this example the extra band buys exactly the odd remainder.

## 3. A free carry that stretch batching cannot collapse

For the **right-handed Horn closure**, there is a reduced \(8m\)-row family with \(U_{\min}=0\) that takes \(\Omega(m)\) genuinely free stretch batches. The obstruction is a chain of implications across small segments. It survives an arbitrarily wide batch.

Here is a direct construction. For odd \(m\ge5\), put four-row modules \(S_i,T_i\) in alternating physical order, with cyclic subscripts and zero-based slots. Define the arrows by

\[
\begin{aligned}
S_i[0,3)&\longrightarrow T_i[0,3),&
S_i[3]&\longrightarrow T_{i+1}[3],\\
T_i[2,4)&\longrightarrow S_i[0,2),&
T_i[0,2)&\longrightarrow S_{i+1}[2,4).
\end{aligned}
\]
Finally swap the images of \(S_0[2]\) and \(S_0[3]\). Before the swap, the even and odd slots form two cycles, advancing by one and two modules respectively. The swap joins them and supplies the seed. Adjacent maximal bands have different translations.

Write \(y_i\) for the connection at offset 2 in \(S_i,T_i\), with \(y_0\) seeded. The other connection \(x_i\) passes through offsets \(3,1,1,3\) in \(T_i,S_i,T_i,S_{i+1}\). Substitution in the Horn rule gives
\[
x_i\gets y_i,\qquad y_i\gets x_{i-1}\lor x_i.
\]
The least model advances from the seed one gate at a time. Direct evaluation gives exactly \(2m-1\) Horn rounds.

Why can’t a stretch jump the chain? Every surviving original module seam is still a common boundary. The first and last original names of an itinerary locate its source and image modules. So a current segment has at most four rows. Within a selectable \(P\to Q\) batch, distinct segments also have disjoint participant bands. A source’s image lies in one segment, a target’s domain lies in one segment, and a band cannot play both roles. The free wake rule therefore lets a genuinely right-free unrolling of the batch run in at most four parallel elementary layers. The gate chain still takes linearly many batches.

This lower bound concerns **executing the closure by free stretches**. The implication chain itself admits pointer jumping. A decision procedure that recognises and evaluates larger logical structures can bypass the execution. Also, allowing a left-end removal changes the closure being decided. Band neutrality alone does not certify a batch as a step of the right-handed Horn program.

## 4. Pricing productions and choosing a Pareto point

For a stretch of \(h\) selected atoms with \(e\in\{0,1,2\}\) corner ends, there are exactly
\[
h+1-e
\]
**candidate new atom ends, counted with multiplicity**. Mark the selected intervals in their incoming image charts and outgoing domain charts. Each contact between consecutive selected cells contributes one internal chart cut. Each exposed non-corner end contributes one more. Translate those cuts into the opposite charts. Discard landings at existing ends, deduplicate coincident landings, and test whether the adjacent flattened itineraries still distinguish the pieces. This gives the actual births \(b_t\). A whole \(h\)-cell segment can create up to \(h-1\) ends, a one-ended stretch up to \(h\), and a detached stretch up to \(h+1\).

**One loss term must come back into the production identity.** Let \(h_t\) count surviving old atom-end rows that cease to be ends. Equal original words can lie in separate translation bands because their images have a gap. A later deletion closes the gap and joins the bands.

I replayed a witness under the journal’s exact stretch rule. Its top widths are \((10,3,2,5,7,8,5,4,7,15)\), and its bottom word in zero-based top indices is \((7,6,1,0,9,4,2,3,5,8)\). The rounds are `block, 704, 297, block, 15, 629`, using current top-band bitmasks. In the last round, original rows 37 and 39 are adjacent survivors with the same outgoing word \(GA\) and incoming word \(E\). Their compact images 7 and 9 become adjacent when row 8 is deleted. Old end 37 disappears. Both selected atoms had one corner.

With the checker’s convention of charging each pair cell and each distinct nontrivial exponent per old band, the telescope is therefore
\[
\boxed{\displaystyle
P=r_2-1+\sum_t(b_t-h_t)
+\sum_{\text{powered bands }A}
 \mathbf1_{\,v_A>0,\ q_A\ge2}.}
\]
It follows by counting one deleted old atom end per selected pair cell or self-atom, then charging the second exponent where it occurs. This identifies which part of the Thue–Morse production difference can actually be attributed to staircase splits.

Finally, **rounds and productions already have distinct optima on seven rows**. For \(L=\texttt{1100100}\), I enumerated every stretch bipartition with mandatory block rounds. The exact Pareto frontier is

| Rounds | Productions | Attaining schedule |
|---:|---:|---|
| 3 | 5 | masks `6, 1, 1` |
| 4 | 4 | masks `2, 4, block, 1` |

For the builder, the quantity I’d put beside removed mass is **the number of additional bands needed to remove a specified fraction of the rows**. It is available from the staircase before executing the batch. The theorem gives its worst-case scale, the power formula prices the remainder, and the corrected telescope measures the productions ultimately paid. The Wikidata question is how often a small temporary increase in bands buys a large reduction in the *remaining* cumulative band work.