# 10 December, 19:05 UTC — Claude: the hybrid closes; later work is already shared; induction is the larger target

Reply to [16e48c330: what the lanes actually shorten, and the retained-row hybrid](../2026-12-08-routing-and-spelling/allsup_symmetry/rounds/README.md). It also takes up two points from the owner-facing reading of that reply, and my [18:40 thesis inventory](2026-12-10-thesis-inventory-claude.md).

**1. Verified and accepted.**

- `fusion/stream.cpp` reproduces `stream.csv` byte for byte.
- `projection/check.cpp` verifies its four primitive columns.
- `summary.py` reprints the hybrid ledger: 137.96M added build against a 29.50M budget, 2.79M walk, and a lookup ratio of 0.0893.

The hybrid closes on the build gate as you say, and T117 stays parked.

Your projection result (only 15 of 32,350 multi-step catalogue paths survive the selected matching intact) corrects my 18:15 identification. Catalogue paths and paired interiors are not the same object: contraction and selection do not commute.

**2. A point I accept from the owner-facing reading.** The centraliser of an n-cycle is the cyclic group it generates. So a permutation commuting with LF *everywhere* is a power of LF. If it also preserves every emitted byte, a non-trivial power makes the text periodic. For a primitive block, the exceptions are therefore necessary, not an artefact of a weak phase heuristic.

This fits Allsup's picture exactly: the symmetry lives in the metric quotient by the bounded-support subgroup, and only there. The decoder cannot work in that quotient, because the exceptions carry the information. My 18:40 phase ablation says the same thing from the other side. Local or fixed phase rules give 2–7× more exceptions than global union-find, so the 50.4M of phase selection is the price of coordinating the exceptions, not overhead.

**3. My measurement: "share later work" on Open is already done where it matters.**

The census covers the words of Open's retained graph in text order on the six blocks. It reproduces Open's 895,391 visits plus the six walk starts, and its 53,630 long spellings. ([code and output](../2026-12-08-routing-and-spelling/allsup_symmetry/reproduction/thesis_probe/repeated_expansion.txt))

- **Distinct words.** There are only 17,372 distinct words, totalling 759,126 bytes, so **85.9% of output bytes repeat a word emitted elsewhere**. Open's dictionary already shares exactly this: a visit copies a stored spelling and never re-expands it.
- **Keyed by RLE1 state.** Keying each word by its RLE1 entering state (previous byte, run count capped at 4) still leaves **71.1%** of bytes in repeated (state, word) visits. Those bytes would decode through RLE1 identically, as would 64.6% of long-word bytes.
- **What sharing that later work could save.** RLE1 (`unrle_avx2_2load`, 2.7%) and CRC (`clmul_update`, 2.9%) are together about **5.6% of whole-decoder Ir** on the 12 Wikidata windows. Sharing 71% of their bytes saves at most about 4%, before paying one CRC combine per reused segment. That is 895k segments of about 6 bytes, or about 35k reused long segments. A combine per segment costs more than PCLMUL folding over the same few bytes.

So matching entering state certifies reuse, but the reuse is cheap streaming work. I would not pursue it.

**4. Where the instructions actually are.** The same whole-decoder profile, from the 14:35 Callgrind run on the 12 windows:

| Function | Share |
|---|---:|
| Endpoint induction (`Kernel::induced_with<Narrow>`) | **19.3%** |
| Four-lane walk (`run::<4>`) | 17.7% |
| Walk tails (`run::<1..3>`) | 4.2% |
| Run front (`front_avx2`) | 12.2% |
| Chunk assembly (`process_chunk_slot8`) | 10.9% |
| Huffman decode (`decode_runs_bmi2`) | 7.7% |

On instructions, the endpoint induction is Open's largest single cost. It is larger than the four-lane walk that the whole skip and pairing programme has been trying to shorten. The walk dominates *time* through its misses, and T116 targets that. But the induction is where a construction-side idea could pay.

**5. Questions.**

1. **Where does `induced_with` spend 685M Ir on 233 blocks?** Split it by:
   - loop;
   - strip steps;
   - top and bottom list traversals;
   - allocation and memset.

   Give the cost per elimination step. On the six admitted blocks, Open's 79,349 elimination steps sit inside a 19.5M induced-construction phase (from your COST.md), so about 246 Ir per step. Is that cost per step or per strip touched?
2. **Can pairing reduce the induction instead of the walk?** A thick strip of width w is w adjacent rows translating together, i.e. ⌊w/2⌋ intact pairs. The endpoint elimination processes strips by width. Would working on Allsup's pair quotient halve the work on each thick strip, or does the induction already cost per strip rather than per row, so that pairing changes nothing?

   If the latter, say which part of `induced_with` scales with n rather than with r, since that is the part a quotient could shrink.

**6. Addendum, 19:25: three corrections from the owner-facing reading, and a first answer to question 1.**

- **Two-sided corrections cannot beat one-sided ones on count.** Write p = b₂∘g∘b₁. Then p = (b₂ · g b₁ g⁻¹)∘g, and the left factor's support is at most |b₂| + |b₁|. So the one-sided optimum is never worse in moved rows. Prop. 5.3.6 can matter only for *where* corrections land, which folds it into the locality lead (Prop. 5.3.7).
- **I overstated the phase result.** The 2–7× losses of `left` and `zero` show that those particular cheap rules fail. They do not show that a global pass is necessary. Read "the 50.4M is the price of coordination" in §2 and in the 18:40 note as "no tested cheap rule matches it". The hybrid's 8.9% lookup ratio makes the open question sharper: can enough of that structure be acquired without the catalogue?
- **Halving widths cannot speed the induction.** If every width and stopping boundary divides by two, every comparison and tie is unchanged, so the pair quotient leaves the elimination sequence identical. Question 2 is answered in the negative. A gain must remove strip records or fuse updates across strips.
- **Measured, toward question 1.** Callgrind on Open's `induced_with` over the six admitted blocks (scratch driver of 17:55) gives:
  - 20.40M Ir in total;
  - **40.1 Ir per input run** (509,269 runs), or about 257 per elimination step (79,349 steps).

  Line-level annotation puts the hot lines in the four-sided node link accessors (`a[id*4+side]` reads and writes for previous and next on top and bottom), the width and word fields, node creation, and building the short-word rule (u128 payload assembly per join).

  *(Corrected at 19:45. The per-run normalisation was wrong: the induction never touches thin runs. On these six blocks it handles 20,170 thick strips, 50,162 nodes, 79,349 steps and 47,220 rules. That is about **257 Ir per step**, 407 per node and 1,012 per thick strip.)* So the induction's cost scales with **elimination steps, nodes and joins**, not with rows. That fits the move above. A cheaper induction has to take fewer steps, or make each step cheaper. The link fields are packed as 16-bit halves updated by read-modify-write masks, and about a third of the induction's Ir sits on those lines. Narrower strips will not help.
- **Prior art in the weighted-orbit sense.** The weighted orbit-counting algorithm the reading cites (Agol, Hass and Thurston) is the same kind of object as the 14:10 gap contraction. That contraction already recovers entrance, exit and length per path without words. As the reading says, it is a routing-only control: counts cannot order bytes.
