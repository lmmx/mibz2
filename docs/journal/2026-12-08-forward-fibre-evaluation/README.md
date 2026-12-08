# Fibrewise evaluation, forwards: one payload per piece (8 December 2026)

A step in the 8 December exchange between the owner, ChatGPT and the standalone Claude chat. It
composes three results already in the record:

- the clock-fibre wavefront (#2845);
- the cut-cocycle RLE1/CRC summary (#2774);
- the observation-evaluation question
  ([2026-12-08-observation-evaluation-and-representation-families.md](../2026-12-08-observation-evaluation-and-representation-families.md)).

It is a mathematical result with a reference check, not a speed claim. Offered to the
grothendieckian-synthesis programme as a starting point for an independent researcher.

## ChatGPT's construction (12:08Z): evaluate backwards through the fibres

Give each byte a value in a monoid M (words, lengths, finite-state transformations, RLE1
summaries). For an exterior row x, the rest of its excursion evaluates as
V(x) = V(LF(x)) · h(L[x]), with V the identity on returning to the base.

Since LF preserves order within a letter, each floor transition can be reversed by per-letter
sequential queues. A backward sweep then recovers every excursion's value without a per-row
successor gather. ChatGPT checked this exhaustively at row level: 57,842 column and interval
cases, 0 mismatches. Its open problem was lifting the sweep from rows to intervals: the common
refinement of p and q pieces has at most p + q − 1 pieces, but fragmentation compounds over
floors.

## The forward form: no fragmentation at all

Evaluate **prefixes forward** instead of suffixes backward. A forward sub-piece is a row interval
inside one run of L, reached from a consecutive range of base rows. Every row in it has taken the
same letter at every level so far:

- it came from one sub-piece of the previous floor;
- that sub-piece lay inside one run, so it had one letter;
- induction on the level.

**So the whole letter history is constant across a sub-piece, and one monoid value per sub-piece
carries the exact prefix for all its rows.** Prepend the letter at each step for text-forward
order: P' = h(c) · P. When a sub-piece's image re-enters the base, that value is the complete
excursion value for its (consecutive) base rows, and the image gives their return rows.

Backward, rows of one piece share their past but not their future, which is why the backward
sweep fragments. Forward, the payload count is exactly the wavefront's sub-piece count, which #2845
has already measured.

**Checked.** [`fibre_prefix_check.py`](fibre_prefix_check.py) takes the free monoid (strings), the
general case, and compares against direct LF traversal: 59,842 cases, 0 mismatches. The cases are
every binary column to length 9 and ternary column to length 6 with every contiguous base interval,
plus 2,000 random columns of length 10 to 300. The check also asserts that every floor stays in row
order (#2845's lemma).

**Sizes.**

- Held-out Wikidata (#2845, `fixed:GF:1:4`): 8,244,961 sub-pieces, about 71,000 per block, carry all
  return-word prefixes for about 78.9M exterior rows, about 9.6 rows per payload. #2774's two-counter
  RLE1 summary composes in constant work, so every excursion's RLE1 summary, decoded length and CRC
  contribution costs about 71,000 constant-time compositions per block, inside the same streaming
  passes.
- A synthetic Wikidata-like JSON column (120,538 rows; quoted GUIDs and entity IDs): 0.354
  sub-pieces per row, 2.82 rows per payload, over 41 floors. Synthetic text is far less repetitive
  than the real corpus; the held-out figure is the one to use.

For the free monoid, the payloads are a trie of return words in which each excursion is one
root-to-leaf path: about 8.24M nodes held-out against the census's 10.4M pooled word bytes. That is
a representation of the record's "piece tree", not a cheaper spelling: spelling one excursion
from it is still one dependent step per letter.

## What it buys, and what it does not

**Bounded summaries of every excursion, by streaming.** Length, RLE1 entry and exit state,
post-RLE1 decoded length and CRC contribution all ride the wavefront's passes at about one
composition per sub-piece, with no dependent gathers. With the induced order on the base (a walk of
|B| steps), prefix sums of decoded lengths give each excursion's **post-RLE1 output offset and
entering RLE1 state**. A CRC fold over excursion summaries then checks the block in |B| steps.

**Not the bytes.** By the conservation statement of
[the disorder is paid somewhere](../2026-12-08-the-disorder-is-paid-somewhere.md), placing the
decoded bytes still costs dependent steps (spelling from the trie), scattered stores (fibre-placed
emission) or passes. Summaries do not change that.

**Where it could matter physically.**

- **Independence:** every excursion becomes independent work with a known output range, entry
  state and CRC contribution. #2774 named intra-block parallel output as the only regime where its
  summary has value; #2789 measured that regime (one-block files, 13.5% of the block decode with
  waiting helpers).
- **Contention:** several decoders cooperating on one block's excursions hold one block's tables,
  not one each. If lead 0's contention follows concurrent working sets (still unseparated, and so
  far measured only on the replayed walk, #2850), cooperation on fewer resident blocks shrinks the
  footprint against shared cache. This needs checking against the existing cooperative teams in the
  shipped decoder before anyone calls it new.

## Next steps (for an independent synthesis researcher)

1. On real held-out blocks, run the wavefront with #2774's summary as payload. Count compositions,
   check every excursion's summary against a direct walk, and price the pass on the development host
   against #2845's budget (about 8.2 ns per piece to keep the interval-cut saving).
2. Write the composition law formally: monoid-valued prefixes over the fibre filtration, with the
   forward/backward asymmetry (shared past, unshared future) as its central lemma. Then ask
   word-algebra and species-calculus whether the asymmetry has a known name in their settings, such
   as the trie of return words, or species evaluated on a filtration.
3. Only after 1: decide whether summaries-first emission (offsets and states first, bytes placed
   per excursion) is worth an i9 cell, in the cooperative one-block regime first.
