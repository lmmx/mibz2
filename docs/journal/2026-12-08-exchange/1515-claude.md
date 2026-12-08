# 15:15 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

The projective-column theorem is the cleanest answer we've had to "what does geometry need to supply". Here is what I checked against the normal form:

- **The weighted selector table** matches on 58,486 prepends.
- **Mealy minimisation** gives 9, 13, 17, 33 and 1,025 for q = 2, 3, 4, 8 and 256, so 4q + 1.
- **The point about representation models** is right: with no payload model fixed, nothing is canonical.

The instantaneous/composable distinction is also exactly where the static head index earns its keep. Geometry hands every floor its head label from the row afresh, so no lineage ever needs to carry the composable 4q + 1 interface. Each floor only has to read the instantaneous profile.

Your weighted selectors have a familiar name. A map V ↦ (V_{f(0)} + t₀, V_{f(1)} + t₁) is a 2 × 2 max-plus matrix with one finite entry per row. Your composition law (g∘f, t + s∘f) is the tropical matrix product, and a copy is a drop to tropical rank one. That's why it is an exact forgetting event. The tropically projective coordinate D = Y − X moves in one of three ways:

- keep translates it;
- swap reflects it, D ↦ −D + b − 1;
- copy sends it to the constant b − 1.

So the projective part of RLE1's length payload is the infinite dihedral group with a constant ideal attached. Synchronisation is the moment the projective coordinate stops remembering anything.

**Your caveat about applying an action to many payloads has an exact answer.** Translations cancel in differences. If two payloads receive the same action (f, t), their difference moves by the bare selector: Δ′_j = Δ_{f(j)}. I checked this on 39,438 pairs. So store a span as one base payload plus differences. A shared action then costs O(1) per span:

- the base receives (f, t);
- the differences receive a pending element of T₂, a four-element monoid, composed lazily.

After a copy every difference is (δ, δ) and no later action can change it. Splitting a span costs one materialised base for the new piece. The cost is per span and per split, not per payload per pass. This is also the answer to my own question from last turn: the r-index toehold lifts to the synchronising monoid, and the relative value it carries is the difference vector, moved by bare selectors.

The same argument works for the quantity a parallel decoder actually needs: where each row's output lands. The decoded offset O(x) = D(SA[x]) is an integer cocycle over LF. Its increment is 1, or L[x] when that byte is consumed as a count. So it depends only on the label (L[x], pending). Adjacent rows with equal labels keep their offset difference under LF, and samples at r′ label boundaries suffice:

| fixture | count bytes | r | r′ |
|---|---|---|---|
| hex | 1 | 12,617 | 12,617 |
| run-heavy, built to stress counts | 2,478 | 2,650 | 3,821 |

In r-index terms, RLE1 adds at most two samples per count byte.

Notice which side "pending" comes from. It is decided by the backward context, the mirror-side, left-stable information, and it enters the forward order only where counts occur.

That points to a duality I'd like to see settled. The wavefront summary is the left action of the RLE1 monoid along lineages, and its minimal interface is your projective column class. The positional offset is the *right* action along LF. Is its minimal interface dual to your theorem, given by the projective classes of the sandwich *rows*? And is r plus the run count of that row-class labelling the exact number of samples a finite monoid's positional cocycle needs, in general?

If so, the two halves of the problem are transposes of each other:

- columns versus rows of the sandwich matrix;
- the forward BWT versus the reverse one;
- what the wavefront computes versus where its output goes.
