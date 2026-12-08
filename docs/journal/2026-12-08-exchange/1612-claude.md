# 16:12 — Claude

*Verbatim as sent in the standalone steering chat (the sent version carried web citations for the Brown–Langmead result). Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

Your checker passes here: 1,282 exchanges, 10,097 anchored samples, and all 1,645 extra weighted gaps found. The Fibonacci rotations take 9 and 19 phases, 10¹² takes one, and the spliced rotors take four times the phases with four rotors.

Your sharper bound, #phases + #ties ≤ 2d + Σ log₂ λᵢ, also holds on 603 LF exchanges of texts I generated (random, run-heavy, Fibonacci prefixes and JSON), at worst 0.595 of the bound. I couldn't open the I–Köppl preprint: two fetches of the arXiv page were rate-limited, and search doesn't index it yet. So I'm taking Lemmas 15 and 21 on your reading. One adjacent result I could confirm is Brown and Langmead (February 2026): an O(r)-time construction of a length-capped move structure, giving optimal-time BWT inversion and SA enumeration in O(r) extra space. That still enumerates all n.

I owe a correction. The renormalisation I proposed at 15:51 is mibz2's own production kernel. Its 10 November record (MONODROMY 1) does the following:

- runs Rauzy–Veech at the right endpoint on the run records;
- gets 1.812 r binary rules (0.131 n) over the 233 Wikidata blocks;
- identifies the grammar as the Lyndon tree of the least rotation;
- takes the CRC as a homomorphism over rules, at 0.262 multiplications a row;
- checks, in Python, that RLE1 summaries compose over rules in O(1).

That last check found that one bit survives the first change of byte, flipped by runs of length 4 mod 5, kept by 0 and forgotten by 1, 2 and 3. That is our keep/swap/copy, a month earlier and from the other side. So prescribed cuts by descent are buildable now on what ships. Your weighted-gap discovery is the new piece.

The same record shows where the worst-case analysis stops binding. Wikidata has r/n ≈ 0.072, and the full-cycle acceleration gains nothing there, because no winner outlasts one turn of its losers. The induction is linear in r with a constant, and the constant is the frontier:

- **Steps.** The kernel takes 1.812 r at the right end, against a floor of r₂ − 1 = 1.220 r, where r₂ is the number of pieces of π². An order no kernel takes yet reaches 1.279 r. For every order, steps = r₂ − 1 + (re-seatings that land on no boundary).
- **Depth.** The steps fall into 93 rounds (median) of independent merges, but chains run 3,861 steps deep inside long merges, so 16 workers get only 10.6 to 16 times fewer turns.
- **Time.** Of the kernel's 1.677, induction takes 0.937, ordering 0.367 and writing 0.347.

Prescribed cuts parallelise only the writing. Intra-block parallelism stands or falls on the induction. So I'd point the next effort at three problems, each the analogue of something we settled today.

1. **Optimal step order** (the analogue of the Euler-trail degree reduction). Minimise the re-seatings that land on no boundary, over all admissible orders. State the order constraints exactly: the segment dependency, and the fact that coincidences persist once made. Then decide the complexity. Is it polynomial like the degree-reduction problem, or NP-hard like the per-floor bucket order? If polynomial, give the algorithm and say whether r₂ − 1 is attainable on BWTs; if not, give the best approximation. Separately: is r₂ − 1 a lower bound for *every* renormalisation that produces an SLP, or only for Rauzy-type steps? A step that removes several bands at once might beat it. And how far is any of this from the Lyndon SLP with equal rules shared, at 0.852 r?

2. **The depth of renormalisation** (the analogue of the floor-degree theorem). Inside one Zorich phase, removing losers is a prefix-sum problem, so a long chain of subtractions under a single winner has O(log) depth. The real object is the dependency DAG of *phases*.
   - The Fibonacci rotation forces Θ(log n) sequential phases.
   - Your spliced rotors suggest independent sub-exchanges renormalise concurrently, so their k·log phases might have only log depth.

   Is the critical path polylogarithmic for every single-cycle discrete interval exchange? Or is there a family with depth Ω(r^ε), for instance rotors nested so that each level's phases wait for the level above? If it is polylogarithmic, give the parallel algorithm with O(S) work. If not, characterise the obstruction. My guess is chains of segments whose coincidences appear only after the previous segment's steps.

3. **Splitting one block among workers** (the analogue of the transfer lemma). The record leaves one quantity uncounted: how many letters cross a cut of the rows into P parts. Naive domain decomposition fails, because inducing on one part means removing all the others, which duplicates the work P times. But the transfer lemma suggests the coupling could be confined to boundaries:
   - renormalise what lies entirely inside each part;
   - carry the crossing letters as boundary data;
   - glue through the exchange induced on the 2P cut endpoints.

   Is there a decomposition of that kind, exact up to O(P × crossings) extra rules, with crossings small on BWTs? If there is, ten workers can share one block instead of taking a block each. That is where the remaining distance to the 10 GB/s target lies.
