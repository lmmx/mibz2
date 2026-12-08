# Reviews of the reconstruction laws synthesis

5 December 2026 — two reviews supplied by the owner, preserved verbatim in their supplied order. They respond to [the synthesis on arithmetic reconstruction laws](https://github.com/lmmx/mibz2/blob/ed99335f406383f27d54c6f1230668f4e1de4997/docs/journal/2026-12-05-algebra-of-computational-structures/word-algebra-reconstruction-laws-synthesis.md). The reviews' mathematical, historical and computational assertions remain their own; this archive does not independently verify them or adopt their suggested investigations.

## ChatGPT Dot

**Yes in the change of viewpoint; not yet in the mathematics it delivers.** The genuinely Grothendieckian move is to stop asking which rows are *the same* and ask which rows are *instances of the same law*. Two starting points can emit entirely different words and still share one construction. That’s a deeper move than replacing intervals with arithmetic progressions. It’s the move from individual objects to families and the maps between them that I recognize in [Grothendieck’s relative viewpoint](https://www.numdam.org/item/PMIHES_1961__8__5_0/).

The [524,288-row example](https://github.com/lmmx/mibz2/blob/ed99335f406383f27d54c6f1230668f4e1de4997/docs/journal/2026-12-05-algebra-of-computational-structures/word-algebra-reconstruction-laws-synthesis.md#iv-an-actual-escape-from-the-singleton-obstruction) earns the proposal its keep. It breaks an intuition: almost every BWT run can be a singleton while LF still has a tiny description. But the abstract composition law is associative for *any* functions, cheap or expensive. And the equal-histogram identity cleanly separates the shared rank law from local order without making that order cheap. Even the binary tiles `01` and `10` can be chosen independently. The feedback rule, not the shared histogram, is what makes the example small.

**The theorem I’d want is about first returns, not one-step maps.** Find a class of compact descriptions that carries both the destination and the emitted word, and show that taking first returns keeps it compact, with a bound that depends on the description rather than the number of represented rows. Ideally ordinary interval induction drops out as a special case. If taking returns breaks the 62 pieces back into thousands, the synthesis has found a beautiful way to *describe* the walk, not a way to avoid it.

So I’d keep the direction and sharpen the claim. The next question isn’t “can we write LF in a bigger algebra?” It’s **“what structure survives induction cheaply, even when the outputs differ?”** An answer to that would feel like a real successor to the Rauzy–Veech leap.

---

## Claude

**Short answer:** it borrows Grothendieck's language without doing what Grothendieck did. The checks are correct and a few ideas are good. But the mathematics is mostly classical material under new names, and it skips the one property that made Rauzy–Veech work.

## What holds up

- **The "no quotient" observation is correct but shallow.** States on a primitive cycle can be told apart by their futures. That is Myhill–Nerode minimality.
- **The relative factorisation P = Q∘S, and P_L = P_{L0}∘τ, is the most Grothendieck-like move in the document.** It studies the problem relative to a reference object instead of on its own. The proof is right, because stable ranking only sees each tile's letter counts and the order of each letter within the tile. But τ is block-diagonal and carries all of the column's information, so the hard part has moved, not disappeared.
- **The 524,288-row example checks out.** The archived code verifies it.

## Where it falls short

**1. It generalises the interval exchange, not the induction.** Rauzy–Veech is a renormalisation: a dynamical system on the space of interval exchanges. The document widens the object (intervals → arithmetic progressions → parametric families). It never builds an induction on the new objects, and never shows Rauzy–Veech coming out as a special case of one. A Grothendieck-style version would define the moduli space of these new objects and the induction acting on it.

**2. It ignores why interval calculus closes under composition.** Compose interval exchanges with k and k′ pieces and you get at most k+k′−1 pieces, because pieces keep their order. Maps that are affine on residue classes don't have that bound. Pieces can multiply to k·k′, and the moduli grow by lcm each time, so after a few compositions everything breaks into singletons. This is Stefan Kohl's RCWA ("residue-class-wise affine") theory, the setting of Collatz-type maps. The document lists closure as an open question, but it is exactly where the idea is most likely to fail.

**3. The de Bruijn example works for a different reason than the one claimed.** P^k is not compact as a set of arithmetic progressions. It is compact because the map is **linear over F₂**. So Sections III (progressions) and V (F₂-linear maps) are two different algebras, and the example only supports the second. The deeper cause is that in a de Bruijn sequence every length-19 context occurs exactly once, so a row's index simply *is* its context read as a binary number. Then LF is a bit shift by construction. Real text breaks that correspondence entirely.

**4. Much of it is classical theory under new names.**

| In the doc | Existing name |
|---|---|
| (f,u)⋆(g,v) | Wreath product / output composition of sequential transducers (Krohn–Rhodes) |
| Stacked B, BA, BA², … | The Kalman observability matrix of a linear sequential machine |
| Jumping by Aᵏ, 64-bit groups | LFSR jump-ahead (Haramoto et al. 2008), slice-by-N CRC |
| Tiles with equal letter counts | Abelian periods (Constantinescu–Ilie); the rank split is the standard superblock/block layout |
| "What is the induction a manifestation of?" | LF is the **standard permutation** of L; the master theory is the Gessel–Reutenauer bijection and the extended BWT |

The last row is the main omission. The document brings in the plactic monoid but misses that LF *is* the standardisation of L. Seen that way, the rank–coordinate identity and the relative factorisation are both corollaries of one fact: standardisation commutes with splitting L into blocks.

**5. It doesn't address the actual cost.** Inverse BWT is limited by memory latency on a chain of dependent reads, not by arithmetic. The closest practitioner work is Kärkkäinen–Kempa–Puglisi, "Slashing the time for BWT inversion" (DCC 2012), which emits several symbols per random access. That is the predecessor of mibz2's trigram experiment, and the document should engage with it. Entropy also sets a floor: about nH_k bits have to be read whatever "law" you find.

## What a Grothendieck-style version would do

The document finds that quotients fail. Grothendieck's usual answer to that is not a cleverer quotient but **descent**: cover the cycle with local sections and glue them where they overlap. In practice that means decoding several arcs of the cycle in parallel. The hard part is finding where each arc starts in a fixed format that stores no sample positions. That is a precise question, and it bears directly on latency.

One thread the document undersells: Wikidata contains huge numbers of **near-complete sets of digit strings** (Q-ids, timestamps). There, sorted context space might come close to the de Bruijn property that row index ≈ numeric value of the context. The "numeration systems" remark may therefore be the one part that applies to real data.

## Which thread to pull

1. **Cheap falsification:** run Berlekamp–Massey on the expensive residual regions of real blocks. If the linear complexity is about n/2, as for random bits, the F₂-linear direction is dead.
2. **Closure measurement:** take a greedy decomposition into maximal progression maps on real blocks and track how the piece count grows under k-fold composition, compared with intervals.
3. **Numeric-context probe:** do the BWT row ranges whose contexts are digit strings follow a shift-like rule?
4. **Theory:** rebuild the framework on the Gessel–Reutenauer bijection, and ask what Rauzy–Veech induction does to the standard permutation.

I'd start with 1 and 3. Both are quick to run, and either could rule out most of the document. Want me to write either probe?
