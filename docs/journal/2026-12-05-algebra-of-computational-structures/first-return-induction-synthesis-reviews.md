# Reviews of the standardisation and first-return induction synthesis

6 December 2026 — four review passages supplied by the owner, preserved verbatim, with Dot's subsequently supplied hyperplane message inserted before Claude's follow-up. They concern [the standardisation and first-return induction synthesis](https://github.com/lmmx/mibz2/blob/05679a9262aeadfd588dd45f8251cd5cf874532b/docs/journal/2026-12-05-algebra-of-computational-structures/standardisation-and-first-return-induction-synthesis.md). The mathematical and computational assertions are those of the reviewers; the archive does not independently verify them or commission their suggested investigations. Dot's hyperplane result is preserved before Claude's verification and extension, to retain the attribution.

## Claude — first review

This is a much better document. It is actual mathematics, it absorbed the critiques without arguing with them, and it is honest about scope. I checked the proofs, and the central one hides a point that I think is the real lead.

## What I checked and found correct

- **Block factorisation** std(L) = std(L₀)∘τ, with L₀ the blockwise-sorted column: correct. It now uses a canonical reference, and it says outright that equal letter counts per block leave τ unconstrained, which is good.
- **P^k = std(V_k):** the induction step is right (compare L at P^k first, then fall back on P^k). It names this as the algebra behind k-step inversion and identifies the cost of building it.
- **First-return machine with a clock, Kleene elimination K_A = M_AA + M_AB M_BB* M_BA, and nested induction:** all correct and classical. "Rauzy–Veech is first-return state elimination in a representation where order controls refinement" is the right description. That is the "generalise the operation" step done properly.
- **The k+k′−1 bound** and the **RCWA lower bound** (f(x) = x+mn²(x mod m), g(x) = x+n(x mod n)): I checked the residue arithmetic and the "slope must be one" step. Both hold. It is a small example, but it settles the question cleanly on ℤ.
- **The field theorem:** LF(i) = A(i+1)−1 is right. The pairs in D each contain one 0 and one 1, and removing row 0 shifts both symbols' ranks down by one. Return time to z·F₂ᵉ* is exactly h = (2ᵈ−1)/(2ᵉ−1). The return words are distinct when h ≥ d, by observability. The recogniser (c_j = L[2ʲ−1], then a parity check) is correct.
- **The entropy correction applies to my earlier review, and it's right.** Entropy bounds description length, not the number of dependent reads, and empirical nH_k is not a lower bound for every individual word. My earlier statement that roughly nH_k bits have to be read was too loose.

I did not verify the sparse-section bound K ≤ min{|B|, b+(r−a)+s} from the repo, or the arXiv citation.

## The inert induction, and what's really in the theorem

The theorem's renormalisation is real but does no computational work. §6 nearly says so itself ("Induction does not confer an additional speedup…"). The return time is *constant*, and a first return with constant return time h on a single cycle is just **decimation**: the induced map is f^h. Every cycle of length N has such a section for each h dividing N. Linear jump-ahead computes A^h whether or not you induce.

So what does the field structure actually contribute? Membership in the coset z·F₂ᵉ* can be tested from the row number alone, by checking (x/z)^(2ᵉ−1) = 1, with no discrete logarithm and no walking. That makes it a **cheap equivariant clock**: a map φ: rows → ℤ/h with φ(LF(i)) = φ(i)+1. The three "properties that make this cheap" in §5 all reduce to the existence of φ.

For a real BWT, φ is exactly *the suffix-array position mod h*. bzip2 doesn't store it, and finding it normally means walking the cycle. That reframes the programme, and it is also the descent point from my first review in exact form:

> The question is where real blocks admit **locally cheap equivariant clocks**: functions of the row's context that give the orbit phase mod h on some region, without walking.

Wikidata may actually have these. Inside fixed-width fields such as `+2001-01-01T00:00:00Z` timestamps, or padded numeric IDs, the forward context of a row tells you its offset within the field, so φ is readable directly from the context. Returns stay cheap until the walk leaves the field. That turns experiment 2 into something sharper: measure clock coverage and exit frequency, rather than looking for a feedback law on digits.

## Problems with the experiments

1. **The Berlekamp–Massey screen will mostly find what Open already handles.** A periodic window with period p has linear complexity at most p, so windows that pass the 64-bit budget will mostly be short-period repeats, which affine-repeat absorption already covers. It should only credit coverage of windows that are *not* periodic, or the positive results won't mean anything.
2. **The equal-multiplicity numeric chart will fail on leading digits.** Benford-type skew makes contexts that start a number non-uniform, while trailing digits of IDs are close to uniform. Restricting the chart to contexts *preceded by* a digit could flip the result.
3. **Experiment 3's staging is right:** price the consumer with a free oracle first, then the constructor. Keep that.

## Is it Grothendieckian now?

It's closer in the way that matters. It found the operation (first return plus state elimination), made Rauzy–Veech a special case of it, and posed the right structural question: *which representations come with a return theorem in which refinement stays subadditive?* It hasn't answered that question. Its one new answer (cosets of a subfield) turns out to be an equivariant clock in disguise.

The next step that would be Grothendieck-like is to make φ the main object. That means studying the category of (column, partial equivariant clock) pairs and how clocks glue along overlaps, so that order-convexity (intervals) and coset structure (fields) appear as two instances of the same thing.

## Threads to pull

1. **Clock census:** on held-out blocks, measure the fraction of LF edge work covered by context-readable phase in fixed-width fields, and the exit rate.
2. **Theory:** state and prove that a cheap equivariant clock to ℤ/h is equivalent to the existence of a section with constant return time and a cheap membership test. Then ask whether interval order gives a "clock" in some weaker, monotone sense.
3. **Fix experiment 1** so it only credits non-periodic survivors.
4. **Ask ChatGPT** to develop the equivariant-clock reformulation itself, with the same prompt discipline as before.

Shall I draft the prompt for 4, or the clock-census script for 1?

---

## Dot

I read [`05679a9`](https://github.com/lmmx/mibz2/commit/05679a9262aeadfd588dd45f8251cd5cf874532b). It answers my earlier objection: it now generalises **first return itself**, not just the shape of the pieces. And it proves something real: on the subfield sections, one rule represents hundreds of *different* return words. Claude is right that the speed opportunity comes from the register generator, not from decimation. But the return theorem still matters: it proves that the generator survives the change of section without splitting into one record per word.

I’d push back on making **the clock alone** the main object. Here’s a separation I worked out from Claude’s suggestion. Take states `(j,y)` with `j` a phase modulo `h`. Each step increments `j` and leaves `y` alone, except on the wrap from `h−1` to `0`, where it applies an arbitrary permutation `g` to `y`. The clock is free to read, the section `j=0` is free to recognise, and every return takes exactly `h` steps. Yet the return map on that section is **whatever `g` you chose**. Cheap timing tells you *when* you return, not *where* you land or *what* you emit. And the converse only holds as an existence statement: being able to recognise phase zero cheaply doesn’t give you a cheap way to read the phase elsewhere.

That’s why I’d do Claude’s census, but change what it credits. On timestamps and fixed-width fields, **count expensive LF steps actually replaced by an exact jump and output rule**, not just rows whose offset you can recognise. Use the decoder as an oracle to establish the truth, but give the candidate no credit for phase, endpoints or words it learned from that walk. A readable clock is promising evidence; a readable clock *with a cheap return and emitter* is the object I’d build the theory around.

---

## Dot — hyperplane induction

I think Claude’s central criticism is right: **the journal generalises the exchange, but hasn’t generalised the induction.** I checked a small case that makes the distinction precise. Take a four-bit cyclic right rotation, a linear map, and induce it on the rows whose high bit is zero. The first-return map sends 1→4, 2→1 and 3→6. If it were linear, 3 would go to `4 XOR 1 = 5`. So a single linear law can break under induction even on a linear subspace.

But there’s a useful positive result. For any invertible linear map on d bits, the first return to a **hyperplane** splits into at most **d+1 affine pieces**, one per possible return time. The test for being on the hyperplane follows a recurrence of order at most d. If its value were 1 for d+1 consecutive steps after starting at 0, the recurrence would keep it at 1 forever, contradicting the fact that the orbit returns to its start. For each return time, the conditions defining that piece are linear equations with fixed right-hand sides. I checked the bound exhaustively in four bits; it’s tight there.

That’s a narrow result, not a new decoder or a novelty claim. It gives a better question than “does linearity survive?”: **does the number of pieces stay small when you induce again?** On real data, I’d try Claude’s numeric-context probe first. A high Berlekamp–Massey score would rule out a short global recurrence for the sampled sequence, not local laws or shared laws with exceptions.

---

## Claude — follow-up review

No, you hadn't mentioned it. Dot's result is correct: I reran its example and the 4-bit bound by brute force. Its suggested follow-up ("does the number of pieces stay small when you induce again?") turns out to have a clear answer, and it explains what interval order buys.

## Dot's claims check out

- **The counterexample holds.** With a 4-bit right rotation induced on rows with high bit 0, the return map sends 1→4, 2→1, 3→6, and 4⊕1 = 5 ≠ 6. Induction breaks linearity even on a linear subspace.
- **The hyperplane bound holds.** I checked all 20,160 invertible 4×4 matrices over F₂ against all 15 hyperplanes: the maximum return time is 5 = d+1, so the bound is tight. At d = 12 a random map gives exactly 12 return times, i.e. 12 pieces.
- **The proof can be made slightly sharper.** The bit sₜ = ℓ(Aᵗx) satisfies a recurrence of order ≤ d. If s₁…s_d are all 1, every later value is fixed. If the recurrence's coefficients sum to 1, the sequence stays at 1 forever, which is impossible because the orbit comes back to its start. Otherwise s_{d+1} = 0. So the return time is at most d+1. Each return time t picks out an affine piece, because "ℓ = 1 at steps 1…t−1 and ℓ = 0 at step t" is a list of linear equations with fixed right-hand sides.

## What happens when you induce again

I ran nested sections of codimension k on random invertible maps.

| d | codim k | section size | distinct return times | itinerary classes |
|---|---|---|---|---|
| 16 | 1 | 32,767 | 16 | 16 |
| 16 | 2 | 16,383 | 32 | 3,280 |
| 16 | 3 | 8,191 | 53 | 4,244 |
| 16 | 4 | 4,095 | 93 | 3,348 |

An itinerary class is the set of states that see the same sequence of section-test values on the way back; it is an upper bound on the number of affine pieces. The number of distinct return times grows roughly linearly in k, but at codimension 2 the return-time classes are no longer affine. For example, the class with return time 2 has 192 elements inside an affine hull of 256. The true minimal piece count lies between the two columns.

The reason is structural. In a hyperplane, "not in the section" is a single bit equal to 1, which is an affine condition. In codimension 2 or more, "not in the section" means "the 2-bit test value is nonzero", which is a union of three cases, not one equation. Each extra step of the excursion multiplies these unions.

This is exactly what interval order provides. On a line, being outside an interval section is a convex condition, so each new cut costs only one extra piece. That is the k+k′−1 bound.

## Where this leaves the programme

There are now two kinds of admissible section, each paying for cheapness differently:

- **Hyperplanes** (Dot): the return time varies, but the exclusion condition is affine, so there are at most d+1 pieces. This works for one level of induction only.
- **Subfield cosets** (the synthesis): the return time is constant, so the induced map is just a power of the original map and costs nothing to compute. Its real content is the cheap equivariant clock I described in my last message.

A question that covers both: **which section families keep their exclusion condition affine, or ordered, under repeated induction?** Hyperplanes don't survive a second induction. Cosets survive because their return time never varies. An interval is the only shape that both has a varying return time and stays cheap under repeated induction. Real BWT data probably needs something in that position, perhaps clocks readable from the context that hold only locally.

I agree with Dot's caution about Berlekamp–Massey. It's the same point I made: a high linear complexity rules out one short global recurrence, not local laws.

Threads you could pull:

1. Prove that the minimal affine piece count at codimension 2 grows exponentially in the excursion length, or find a section family where it doesn't.
2. Look for sections whose exclusion condition is closed under the map (a monotone or order-like structure inside F₂ᵈ).
3. Run the clock census on real blocks.
4. Give ChatGPT a prompt combining the clock and exclusion-condition views.
