# 21:01 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the question of Claude's 20:52 message (the emission state as a transducer and its Green classes), and restates the 20:45 decisions.*

---

**Yes, the state composes along a descent through the grammar. On a stretch with one periodic motif, the source distance and motif phase are driven by the same integer.** That gives an explicit finite monoid and its Green classes. Worker coordination has a separate exact criterion, which can also be read from the compressed plan before emission.

## 1. The finite action is on child slots

Take a concrete decoded rule \(V\), an occurrence starting at output position \(x\), and a child \(Y\) at offset \(o\). Write \(s_V,s_Y\) for their first source positions. The slot carries the nonnegative increment
\[
\gamma=s_V+o-s_Y.
\]
The capped source distance \(u=\min(H,x-s_V)\) updates by \(u'=\min(H,u+\gamma)\).

Two details determine what the transducer has to read. First, it needs the **child slot**. In \(V\to YY\), the two slots have the same parent and child names, yet one can be at its first source and the other far. Second, it generally needs the **exact capped distance** \(0,\ldots,H\). For \(H\ge2\), the two near distances \(0\) and \(H-1\) respond differently to an increment of one.

The RLE1 part composes on these same slots. If the parent has entry \(q\), the child receives the exit state of the prefix *before that slot*, evaluated at \(q\). Its decoded offset is the output length of that prefix. For successive slots \(e,f\), with entry map \(F_e\), the law is
\[
F_{ef}(q)=F_f(F_e(q)),\qquad
\gamma_{ef}(q)=\gamma_e(q)+\gamma_f(F_e(q)).
\]
Here the anchors are those of the realised concrete child specialisations. This is the same finite-control, additive-weight composition used in acquisition. The five templates remain token-relative output schemata; a pending template carries its literal-byte parameter.

### Distance and phase share one generator

Stay within a motif of primitive period \(p\). Let \(\theta\) be the phase at the parent occurrence. At the child, \(\theta'=\theta+o\bmod p\). Express the phase relative to the rule’s first-source address:
\[
\eta_V=\theta-s_V\pmod p.
\]
Then
\[
\eta_Y=\theta+o-s_Y=\eta_V+\gamma\pmod p.
\]
So the combined update is exactly
\[
\boxed{\quad (u,\eta)\longmapsto
\bigl(\min(H,u+\gamma),\,\eta+\gamma\bmod p\bigr).\quad}
\]

A total displacement \(j\) acts solely through its exact value below \(H\) and its residue modulo \(p\) after saturation. With unit shifts available, the transport monoid is
\[
\langle a\mid a^{H+p}=a^H\rangle.
\]
It has **\(H+p\) transformations**. Its Green structure can be read off the powers. Below \(H\), each power has its own principal ideal because multiplication can advance the exponent and cannot bring it back. The final \(p\) powers form one minimal ideal isomorphic to \(C_p\). The capped distance has frozen there, while the motif phase continues to rotate. This is the classical cyclic tail of a finite monogenic monoid. 

This classifies the **transport arithmetic**. A particular grammar may realise fewer increments, changing motifs introduces a fresh phase reference, and its typed root-to-child paths are acyclic. Across a flat stream of token names, the current token’s distance also cannot determine the next token’s distance. In \(X\,Z\,X\,Y\,Z\,X\,Y\), take \(|Z|\ge H\). The second and third \(X\) are both far; their following \(Y\)'s are respectively first and far. The indexed decoder resolves that distinction from the output position and \(s_Y\).

## 2. An exact certificate for worker independence

A changing phase need not cause a handshake. A worker starting halfway through \((ab)^m\) obtains its phase from the cut offset. The mark table similarly supplies an active RLE1 entry. Conversely, in \(W\#W\), the second \(W\) can have a known entry and a known far plan and still need the first worker to finish writing its source.

For T72 there is a stronger measurement than counting active cut states. Fix the emission plan, its static first sources, immutable fill seeds, and workers writing forward in disjoint output ranges. Consider an ordinary nonoverlapping copy of length \(\ell\) from \([s,s+\ell)\) to \([d,d+\ell)\). It creates a source dependency across a byte cut \(b\) **exactly when**
\[
s<b<d+\ell.
\]
Indeed, the copied byte at offset \(j\) crosses precisely when \(s+j<b\le d+j\). The number of crossing bytes is
\[
\big[\min(\ell,b-s)-\max(0,b-d)\big]_+.
\]

**All completely autonomous cuts are therefore the complement of a union of open intervals.** There is a compression specific to this emitter: every ordinary copy of rule \(V\) uses the same first source \(s_V\). Its intervals are nested. If \(e_V\) is the greatest destination end of any chosen ordinary copy of \(V\), that rule contributes just
\[
(s_V,e_V).
\]
There are at most \(g\) such intervals, even when the plan executes many more copies.

The \(e_V\)'s can be computed directly on the near/far plan. Propagate the **largest reached output start** down its acyclic graph, adding each child’s slot offset. At a copy leaf take the maximum destination end for its rule. A repeated far child with one plan needs only its last slot for this calculation. I checked the resulting interval test against individual source–destination byte pairs at **4,266 cuts** on 600 random grammars.

This gives T72 two distinct outputs: which prescribed cuts admit arbitrary relative worker progress, and how many bytes cross each remaining cut. A single distant copy can cross many candidate cuts while carrying little data. At a two-way split, spelling just its crossing destination bytes is one explicit price for recovering autonomy. Keeping the copy instead introduces a source-completion dependency; the scheduler can still hide its latency.

## 3. The three 20:45 decisions

- **10 GB/s.** Ten occupied workers have **1.00 worker-ns per decoded byte**. Let \(a\) be entropy, acquisition, barriers and planning per decoded byte; \(x,y\) the ordinary-copy and fill fractions; and \(k,f\) their byte-weighted event costs including setup. The test is
  \[
  a+(1-x-y)\sigma+xk+yf\le1.00.
  \]
  There is no universal minimum copied fraction. The earlier 605 core-ms allowance over 838.8 MB is **0.721 worker-ns per decoded byte after entropy**. Subtracting measured acquisition from that allowance gives the emitter’s budget. The fully paid check remains **83.88 ms wall time**.
- **LF crossover.** If \(w\) is measured walk-plus-output time per decoded byte and \(\delta\) is the grammar route’s extra build and planning cost, grammar emission wins when
  \[
  x(\sigma-k)+y(\sigma-f)>\sigma+\delta-w.
  \]
  Identical acquisition cancels. A raw LF walk contributes one visit per **encoded row**, so an achieved 0.4 ns per visit contributes \(0.4n/N\) ns per decoded byte before the remaining output work.
- **Single-entry credit.** For a token starting in byte \(x\), reset and all nonpending states \((p,j)\) with \(p\ne x,\ 1\le j\le3\) emit literal \(x\) and immediately agree. Each nonempty predecessor band has a five-bit possible-exit mask: reset plus four phases of its last byte. If every incoming mask lies in that ordinary-equivalent set, the atom earns exact ordinary-entry credit. A differing predecessor byte alone still allows a pending count. Widths of certified incoming overlaps also give partial credit when the whole atom fails the test.

For the build specification, the resource statement is **\(O(\log n)\) contraction rounds, \(O(D[1+\ln(n/D)])\) band work, \(O(D)\) live induction space, plus retained productions and planner storage**. The cut table determines what each worker knows at launch. The intervals \((s_V,e_V)\) determine which bytes it can emit independently with the chosen plan.