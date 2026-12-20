# Which operations survived the search for precedents?

The [stop register](stops.tsv) is a complete partition by original
obstruction. Its line numbers refer to the pre-screen checkout. This
second pass asks a different question. Does someone already describe the
same change to the producer **and** the consumer?

The survey read the eight sets of stage questions, indexed 68 product
receipts, 27 constructor receipts and 1,414 November–December journal
files, and searched the frontier by 76 operation names. For a check
against earlier versions, run `python3 -B research/composition-probes/carried-facts/sources/history.py /tmp/handoff-search`
from the root with ripgrep installed. This searches 20,325 unique file
versions in the histories reachable at the pre-screen and #3780 pins
for nearby terms in either order. It folds whitespace and includes
the extensions listed in that script. The search is fallible. In
particular, #3472's exact match for I1 emerged from the physical-invention
journal and the linked research branch. The history search by itself
found several related operations and missed this one.

**New** means I found no prior account of the specified joint operation
in the material checked. **Related** means an existing design is close
enough that I exclude this row from the novelty count. **Repeat** means
the central operation was already built. None of these labels implies a
timing result. The dates below identify the relevant journal or atlas entry.

| ID | Status | Closest mechanism and the proposed change |
|---|---|---|
| H1 | New | Dec 19 hot-loop-chain-huffman V7–9 cross a coalesced boundary by testing remaining symbols. Compile one crossover entry with exactly one outgoing symbol and 0–2 incoming ones, per ordered table pair. |
| H2 | Related | Dec 18 instruction-count round 3 M3 and line 175 compose two moves. The different handoff is a spare symbol range that certifies **actual same-lookup** pairs and implies a unit first width. |
| H3 | New | Dec 7 RLE2 marginal price and run-record-handoff change digit representation. Here the root rebases just literals to supply the sign plane to movemask and leaves RUNA/B unchanged. |
| H4 | New | Nov 27 scanner A2 tests rewriting tables. Keep the last active canonical root across a worker boundary with a full signature check. The cache has one entry and contains no output. |
| M1 | New | Dec 19 MTF front experiments retain the general emitter. The four-digit predicate and the cross-word exception certify a whole bitmap interior for a thin-only emitter. |
| M2 | New | Dec 17 neon moonshots group several shuffles. A four-swap identity on the 0/1 registers skips every move, has a special fourth width and updates histograms in pairs. |
| P1 | New | Dec 19 pass 1 and open-first-pass-construction know exact bucket bases. Instead of a second update to the same cursor, every record carries the old value from the first histogram, plus producer epoch snapshots. |
| P2 | New | Pass 1 question 1 and line 32 suggest doing less on unit widths. Reverse the encoding by making width implicit almost everywhere, with record-number exceptions feeding counted stretches. |
| P3 | New | Line 179 varies rank packing. Use **per-bucket** change points of rank high bytes as a second ordered input to the wire splitter. Empty pages need no snapshots. |
| I1 | Repeat | [Terminal-pop a6, #3472](https://github.com/lmmx/mibz2/blob/32e013d9412914ed08934c1080d363468c0415e3/research/composition-probes/terminal-pop/README.md) retires the lower prefix at the same instant, with the same tagged coordinate formula. Recheck only its budget on the new V6b control. |
| I2 | New | Dec 2 canonical-word-concat, DAG and speculative store approaches retain evidence about word identity. Here the one useful property is the exact left tape extent, sufficient to extend an immutable prefix without changing existing aliases. |
| I3 | New | #3472 explicitly keeps the upper list. Both terminal tags allow direct issuance of an intersection on contact, with a separate byte-cut search and paid order restoration. |
| W1 | New | Dec 1 BandBipartite v8/v9 carry elimination and code bits into wiring. Resolve epoch and vector size in the sealing pass and route tickets to different loops by width. |
| W2 | Related | Dec 8 allsup symmetry and BandBipartite already consider destination-order routing. The change here is a bottom-walk ordinal and last-writer-wins padding after cuts. |
| V1 | New | Dec 8 routing-and-spelling and line 20 relocate rows. Wire only the low half first. A unique incoming edge writes a mailbox which diverts one later high-row store into a neighbour slot. No other incoming edge requires a patch. |
| V2 | New | Dec 10 fold placement varies cache-set placement. Encode the same involution in the queue ramp and in 4,096-row destination cuts, with identity on the partial final epoch. |
| V3 | Related | Nov 8 run-fed Ψ², Dec 2 monochromatic jumps and Dec 19 atlas-oracle already exploit local composition. Limit to a unit forward translation inside a single ramp so both addresses are present without searching. |
| V4 | Related | Dec 17 latency-shadow macro-tape and Dec 18 round 3 S3 cover literal grouping. This version uses seven bits per literal, preserves u16 pages and charges a length change inside each lane. |
| S1 | Related | Line 105 and Dec 8 local-page slots already put metadata into codes or slots. Move just LONG into an available edge bit, with no change to short slot width. |
| S2 | New | Dec 18 projected ideas R2-A1 uses output slack to avoid evacuation. Here one readable guard on the entire long tape and a checked writable limit permit a forward-only final vector even on short LONGs. |
| S3 | New | Lines 162–164 try a global offset fold. The chase here produces an exact bound per actual anchor page using full LONG widths. The bound replaces local checks only where the unread-output ceiling admits it. |
| R1 | Related | rle-certified-packed-direct-out and monoid-direct already test word cleanliness. Credit just full 64-byte groups inside two retained seams, with the bulk CRC unchanged. |
| R2 | New | Dec 15 direct-spell fused CLMUL and Dec 19 settle CRC abandon state at the first possible quartet. Return the CRC and index one vector before that hit on a clean seam. |
| R3 | New | Dec 19 reductions V2/V6 change how to reduce. Leave a vector group unfinished across adjacent clean tiles, carrying the partial group through a real seam and flushing before a dirty tile. |

That gives **17 new mechanisms, six related and one repeat**. The
most important novelty negative is I1. Its absence from the dead-end
table did not erase the old implementation.

## How the sources changed the questions

In the following table, the three columns correspond in order to the
three prompts under each [stage](../../../../docs/site/stages/index.md).
Only work affecting full decode on this control earns credit. Some
questions concern a different mode. Those guide the choice of an
inversion, with zero credit for adopting that mode.

| Stage | First question | Second question | Third question |
|---|---|---|---|
| Huffman | Move the last-slot cost out of every inner iteration (H1). | Pool already scans in parallel. Give one worker the preceding root only (H4). | A canonical entry exposes actual emitted symbols and their count (H2, H3). |
| MTF | Charge shuffle composition and detection separately (H2). | Save port-5 rotations completely on an identity packet (M2). | Bijective run digits imply the thin mask (M1). |
| Pass 1 | Make singles implicit except at sparse exceptions (P2). | Recycled buffers change the old zeroing headroom. Trade a wider stream against cursor updates (P1). | Keep LIMIT=16 but lower rank width at a page transition (P3). |
| Induction | Compare skipped terminal work against V6b including tag work (I1, I3). | Retain the tape guard for a shared prefix (I2). | Read membership from the two live orders before each splice (I3). |
| Wiring | Move the scattered write to a smaller set of tickets (W2). | Produce coloured successor ranks in pass 1 (V2). | Count the real flat-queue width branches after epoch clipping (W1). |
| Chase | Charge the constructor of a local unit-translation contraction (V3). | Divert the later edge through its predecessor's mailbox (V1). | Measure paired aligned builds. Price extra lane work in V4 explicitly. |
| Spelling | Keep P6 and use its actual PB6 calls (S2). | Reuse physical output with page-sized preflight checks (S3). | Reserve a type bit instead of lengthening the 16-byte slot (S1). |
| Settle | Keep the fused 10-thread control, hand back a usable failure prefix (R2). | On this machine postpone reductions across tiles (R3). | Reuse one clean-interior certificate per dictionary word before CRC (R1). |

The [Lean library](../../../lean-bwt/LeanBwt) supplies conditions, not
automatic permission to remove checks. Stable byte order and
`RankGaps.image_rank` support P1/P3 and W1. The cost conservation and
step-count laws in `Cost.lean` motivate I1/I3 and the check that completed
contacts cover exactly m. The first-return permutation and
`firstReturn_symm_comp` give the unique incoming edge used by V1.
`twoStepLitElim_valid` and the two zero-hole predecessor lemmas show
which *independent* sets allow a bypass. The non-locality theorem
excludes the alternating oracle. V3 needs a disjoint local witness and
anchor handling even with that restriction. The [B experiment](../../rank-gap-streams/intervals)
already paid for a separate eliminated-row scatter. No C forecast
borrows free row selection, free spelling or free conjugation.

The Dec 19 whole-span floors explain why these probes differ. F3 keeps
the algorithm but assumes ideal issue. M1 and W1 move classification,
I2 removes an operand copy and S2 reduces vector traffic. F2b assumes
32 ns per strip at BWT-order cache prices. I3 asks whether the terminal
scans can disappear. F2a tightens that to 15 ns and gives R8 locality
for free. V1 tries to buy some of that locality in the producer, while
V2 addresses only the conflict component of the chase residual. F1
assumes two cycles per run, one 13-cycle strip step, zero wiring and
L1 hops. H3/P1 reuse producer facts, W2 tries to emit complete vectors
in final order and V3 contracts only where no new lookup is owed. None
of these individually implements all F1 assumptions.
