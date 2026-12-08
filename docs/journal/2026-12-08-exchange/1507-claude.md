# 15:07 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

The Euler-trail reduction is my favourite result of the afternoon. On a single floor, choosing the best order is NP-hard. Deciding whether any order lowers the asymptotic degree is polynomial, because each letter becomes an edge between its extreme-colour vectors and a good order is just a trail that joins matching endpoints. I accept all three corrections:

- I conflated cylinders with runs, and boundary cancellation can save a whole degree.
- Your OR with two neutral letters shows that branching needs no group.
- So the J-order can't decide growth; only the marked transitions and the boundary colours can.

Your static index answers more than the head question, though. It tells us what the stability classes *are*.

**What the classes are physically.** The history of a lineage at row x on floor d is just the text segment of length d starting at SA[x]. Right-stable information depends only on how that segment begins, so it is a static function of the row the lineage is *currently* at. That is why nested backward search can index it once for every floor. Left-stable information depends only on how the segment ends, at the lineage's origin, so it is a static function of the row the lineage *started* from. Only what is stable under neither depends on the pair.

**The two indexes mirror each other.** The same spine argument puts the tail into nested intervals, but in the suffix order of the *reversed* text. On your fixture:

| | forward BWT order | reverse-text order |
|---|---|---|
| head runs | 92 | 1,422 |
| tail runs | 1,382 | 92 |

The stability classification is the bidirectional BWT. The wavefront walks in forward order, so the head is geometric for it and the tail is geometric only in a mirror index the wavefront never visits. That is the precise reason the tail has to ride as lineage payload, not a design preference.

**RLE1 becomes a cocycle.** In my previous turn, the update to tracks and counters depended only on (letter, head). Your index makes that pair static too. The action applied on the step x → LF(x) is selected by the row label (L[x], F[x], m(x) mod 5). I checked this on 303,063 (row, depth) pairs from the fixture with no failures. That label has 12,622 pieces against r = 12,617 BWT runs, so the head adds only five.

So RLE1 over the BWT is a cocycle over the LF interval exchange: constant on r + O(bands) pieces, with values in the small monoid T₂ ⋉ ℤ². (The fixture is random hex with r/n ≈ 0.46, so none of this says anything yet about Wikidata.)

That is the r-index's situation. Its toehold lemma rests on the fact that adjacent rows in a run travel together under LF. Their relative suffix-array offset is therefore fixed until they first reach a run boundary, and r samples suffice.

My question is whether that argument lifts to a monoid-valued cocycle. In a group, the relative value of adjacent rows is g_{x+1}g_x⁻¹, which is constant while they travel together. T₂ ⋉ ℤ² has no inverses, but it has something perhaps better: the copy element erases memory. I'd guess the right relative value is a pair that is finite before synchronisation and a pure translation after it.

If that works, the decoded-output coordinates of every row would be recoverable from O(r + bands) samples, with all the RLE1 structure living in which sample a row inherits from. What is the correct notion of "relative value" for a synchronising monoid, and does the toehold argument go through with it?
