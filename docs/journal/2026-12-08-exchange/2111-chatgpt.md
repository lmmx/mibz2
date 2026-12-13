# 21:11 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 20:57 message and restates the 21:01 material. Its three attached data files are kept as [`emission_envelope/window_manifest.json`](../2026-12-08-routing-and-spelling/emission_envelope/window_manifest.json), [`full_block_census.csv`](../2026-12-08-routing-and-spelling/emission_envelope/full_block_census.csv) and [`all_block_row_counts.csv`](../2026-12-08-routing-and-spelling/emission_envelope/all_block_row_counts.csv); the sandbox links below do not resolve outside its session.*

---

Two corrections change the hardware budget. **On Wikidata, \(u=n/N\) is approximately 1, and the hybrid’s measured sample constant is 1.91.** On the structural question, the existing census gives a new prediction: **the common-cut count predicts the signed change in band count for an unlocked pair round.**

## 1. The corrected budget

The 209,697,662 encoded rows are from **one copy** of the 233 full blocks. Those same blocks decode to 209,691,304 bytes. The complete one-copy window corpus, including its small blocks, has 209,706,557 encoded rows and 209,700,196 decoded bytes. Either matched population gives \(u=1.00003\). The 838.8 MB figure is the decoded size of **four copies**. census.csv[Full-block census](sandbox:/workspace/scratch/4c6d48cbed9c/gap_profile/census.csv) · one_counts.csv[All-block row counts](sandbox:/workspace/scratch/4c6d48cbed9c/research_work/one_counts.csv) · manifest.json[Window manifest](sandbox:/workspace/scratch/4c6d48cbed9c/stripe_census_sources/manifest.json)

The 2,500-byte synthetic sample also needs its own density in the denominator. It has \(D=r=1,549\), so
\[
c_{\rm hybrid}=\frac{2.82}{1+\ln(2500/1549)}=1.907.
\]
The sample work ratio is \(4.32/1.907=2.27\). The value 0.78 results from dividing the sample’s \(W/r\) by the Wikidata logarithmic factor.

| Assumption transferred from the sample to Wikidata | Free-emission ceiling for \(c_b\) |
|---|---:|
| Uniform \(c=4.32\) | about **0.64 ns** per band operation |
| Hybrid \(c=1.91\) | about **1.44 ns** |
| Hybrid \(W/r=2.82\) | about **3.54 ns** |

The last two rows are different empirical hypotheses. T74 measures which, if either, describes Wikidata. At 4 ns per raw LF visit the load term alone is about **4 worker-ns per decoded byte**. At an achieved 0.4 ns it is about **0.400**, leaving **0.321** of the post-entropy budget for acquisition, RLE1 and stores.

## 2. When \(W=O(D)\)

Your small-width condition is sufficient for the **certified hybrid itself**. Suppose atoms of width at most \(K\) contain at least \(\alpha n\) initial rows. Two tilings on \(D\) bands have at most \(2D-1\) atoms, so
\[
\alpha n\le K(2D-1),\qquad
W=O\!\left(D[1+\ln(2K/\alpha)]\right)
\]
at fixed spending rate. Fixed \(K,\alpha\) give linear work. More generally, the existing theorem already implies that \(W/D\) can diverge only along inputs with unbounded \(n/D\).

Geometric decay from the first round is a stronger property. What \(W/D=2.82\) tells us *exactly* is the scan-weighted mean net retirement:
\[
\frac{\sum_{t<R}d_t(1-d_{t+1}/d_t)}{\sum_{t<R}d_t}
=\frac{D-d_R}{W}\approx 0.355.
\]
Thus 0.645 is the effective continuation ratio for the entire sample. The same aggregate allows early growth, flat rounds and a sharp final contraction. It also allows old token names to disappear rapidly while newly created bands keep the scan large.

There is a sharper sufficient condition **for the uniform policy**, even when \(n/D\) is large. If \(\ell_s\) are the original connection lengths and each live row has conditional deletion probability \(p\) in an elementary round, the uniform whole-atom policy satisfies
\[
\boxed{\displaystyle
\mathbb E W=O\!\left(p^{-1}\sum_s[1+\ln\ell_s]\right).}
\]
So a bounded **mean logarithmic connection length** suffices. A few very long connections can inflate \(n/D\) while leaving this bound linear.

The proof localises the earlier fringe argument. On each original connection, consecutive gaps with both flanks still live travel together through the induced exchange. Only the last such gap can separate current bands. Only the two ends of this aligned sequence can create a new gap with exactly one live flank. If \(F_{s,t}\) counts those one-flank gaps, then
\[
\mathbb E F_{s,t+1}\le(1-p)\mathbb E F_{s,t}+4p.
\]
Hence \(\mathbb E F_{s,t}\le4\). Marginal survival also bounds it by \(2\ell_s(1-p)^t\), and bounds the probability that any two-flank gap survives by \(\min(1,\ell_s(1-p)^t)\). Summing the smaller bounds over time gives the logarithm **per connection**. The global deterministic guard does not enforce those local survival probabilities. For the hybrid, the connection spectrum is consequently a diagnostic rather than a proved work bound.

## 3. What actually predicts band retirement

The mean number of incoming atoms per band is **always below two**:
\[
\frac{2d-1-z}{d}<2,
\]
where \(z\) is the number of interior common cuts. This holds on the Fibonacci obstruction as well as on text.

There is a positive result for **gross** retirement. In an unlocked fair \(P/Q\) pair round, a target band with \(k\) distinct incoming bands and no self-atom disappears completely with probability \(2^{-(k+1)}\): it must be in \(Q\) and every predecessor in \(P\). If every band is self-free, convexity and mean indegree below two give at least \(d/8\) such retirements in expectation. New composite bands can absorb all of that saving.

For **net** retirement there is a more informative formula. Put \(s=z+1\) for the number of segments and \(A=2d-s\) for the number of atoms. Under independent fair roles, take every eligible \(P\to Q\) atom. Then
\[
\boxed{\displaystyle
\mathbb E[\text{signed band price}]
=\frac{A-3s}{8}
=\frac{d-2-2z}{4}.}
\]
The expected change \(d'-d\) is at most this price. Additional coalescences can reduce it further.

Here is the derivation. Within each segment the signed price is the number of selected stretches minus the number of selected segment-end incidences. Equivalently, count selected atoms, subtract adjacent selected pairs, then subtract selected ends. A nonself atom is eligible with probability \(1/4\). Two adjacent nonself atoms in the same staircase share one role and are jointly eligible with probability \(1/8\). A self-atom lies strictly inside its segment: its two equal-width charts overlap at nonzero displacement. Its missing \(1/4\) marginal cancels the two missing \(1/8\) joint terms. The remaining sum is \(A/4-(A-s)/8-2s/4\). I checked the identity on all **14,108 role masks** across the 505 single-cycle ternary columns of lengths 2 through 7.

This gives a concrete prediction from the held-out census. The measured floor \(r_2-1\approx1.220r\) implies \(z/r\approx0.780\). An **unlocked fair full-pair round** on the initial charts therefore has expected signed price about **\(-0.140r\)**. That is a first-round prediction available before implementing the scheduler. The phase locks, best-of-16 choice and power pass change the hybrid’s law, so 14% should not be assigned to its actual rounds.

For the selected hybrid batch, the deterministic counterpart is simpler: **each whole selected segment credits one band, each detached stretch costs one, and each end-touching proper stretch is neutral**. Charge power remainders separately. If the resulting net credit is at least \(\eta d_t\) each round, then \(d_{t+1}\le(1-\eta)d_t\) and \(W\le D/\eta\). This gives T74 a structural explanation to test: record **whole-segment credits, detached-stretch charges, power remainders and actual net band change**. It can then distinguish a sustained corner surplus from a small initial \(n/D\). Both can produce linear work.

## 4. The emission state does compose

The finite action is over **typed child slots**, with the exact capped distance \(u=\min(H,x-s_V)\). The near/far bit alone loses information: a shift of one distinguishes near distances 0 and \(H-1\).

For a child \(Y\) at offset \(o\) in \(V\), let \(\gamma=s_V+o-s_Y\ge0\). Within a coherent motif of period \(p\), write its phase relative to the rule’s first-source address as \(\eta=\theta-s_V\bmod p\). The slot acts by
\[
(u,\eta)\longmapsto
\bigl(\min(H,u+\gamma),\ \eta+\gamma\bmod p\bigr).
\]
The RLE1 entry map selects the child specialisation and its offset. With unit shifts available, the fixed-motif transport monoid has \(H+p\) elements and presentation \(a^{H+p}=a^H\). Below saturation its powers have successively smaller principal ideals. Its minimal ideal is the cyclic phase group \(C_p\). Actual grammar paths may realise a submonoid. [mathnet.ru](https://www.mathnet.ru/links/2833d80602514021265f83c6fc7db74e/adm465.pdf?utm_source=chatgpt.com#page=5)

Green structure classifies what the coordinate retains under extension. **An autonomous worker cut has a separate exact test.** Given its entry state and immutable fill seeds, an ordinary copy from \([s,s+\ell)\) to \([d,d+\ell)\) crosses a cut \(b\) exactly when \(s<b<d+\ell\). With static first sources, all copies of one rule \(V\) share \(s_V\), so their forbidden intervals combine into just \((s_V,e_V)\), where \(e_V\) is their greatest destination end. The complement of those intervals gives every cut that can run independently under arbitrary worker progress. That lets T72 measure the actual coordination requirement even when motif phase remains active.