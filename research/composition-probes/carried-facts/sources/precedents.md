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
| P1 | Repeat | [Per-run ordinals, #3493](https://github.com/lmmx/mibz2/blob/7876bc7d4d6a8ab87cf90a2b098c6eb292cea078/research/composition-probes/retained-rank-events/README.md) already carried the exclusive thin prefix in a 32-bit event. The changed epoch snapshots leave the main operation intact. The earlier joint ratio was 1.0888. |
| P2 | New | Pass 1 question 1 and line 32 suggest doing less on unit widths. Reverse the encoding by making width implicit almost everywhere, with record-number exceptions feeding counted stretches. |
| P3 | New | Line 179 varies rank packing. Use **per-bucket** change points of rank high bytes as a second ordered input to the wire splitter. Empty pages need no snapshots. |
| I1 | Repeat | [Terminal-pop a6, #3472](https://github.com/lmmx/mibz2/blob/32e013d9412914ed08934c1080d363468c0415e3/research/composition-probes/terminal-pop/README.md) retires the lower prefix at the same instant, with the same tagged coordinate formula. Recheck only its budget on the new V6b control. |
| I2 | Related | The [archived flat-tape experiment](https://github.com/lmmx/mibz2/blob/cef2f3b053c327bb9092c659e0542940ac9cb4b7/research/composition-probes/swct-reclaim-flat/PROTOCOL.md) appends in place to a dead left extent and reclaims space. An immutable live prefix can share the same trick without rewind. |
| I3 | Related | [Dual-terminal discharge, #3495](https://github.com/lmmx/mibz2/blob/010f812def440cda2cb46402764271ffa4847326/research/composition-probes/dual-terminal-discharge/README.md) already tests both terminal coordinates and emits on contact. It pre-splits the upper list by byte and epoch. I3 would pay to search and restore order later. |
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
| R2 | Repeat | [Dec 19 settle variants V4/V6](../../../../docs/journal/2026-12-19-hot-loop-chain-settle-crc.md) already reuse the pre-hit CRC. Rolling back one additional vector changes the usable length, leaving the core operation unchanged. |
| R3 | New | Dec 19 reductions V2/V6 change how to reduce. Leave a vector group unfinished across adjacent clean tiles, carrying the partial group through a real seam and flushing before a dirty tile. |

After the branch check below this gives **13 provisionally new
mechanisms, eight related and three repeats** in the original 24.
These labels revise the first-pass novelty classification only. The
ranking and all recorded measurements stay frozen.

## Second search and corrections

The original history search missed several research branches and
two short delta summaries that named the operations differently.
The first search also mistook the extra rollback distance in R2 for
a new mechanism. Revisit every joint operation with [broader
terms](branches.py), including preserved branches, research overlays,
the accompanying patches and scripts, and the other arm names of
each matched comparison. The search now includes the original
20,325 versions within a total of **41,182 distinct blobs**. Check
the proposed intermediate and its consumer against the actual source.
That removes P1, I2, I3 and R2 from the novelty count.

For example, the dual-terminal branch issued tags containing a source,
a destination and epoch information. The diagonal study partitioned
wires by width to choose between two induction problems. The two are
important near misses for W1. Neither describes the joint operation
of cutting the already solved bands at rank-queue epochs during seal
and sending them to three different width-specific fill loops. The
negative finding is bounded by the sources, vocabulary and manual
checks. It cannot exclude an undocumented or independently named
precedent.

The snapshot at 03:25 UTC included 4,003 remote heads. Exclude the
lease, swarm, presence, queue, wait, evidence and bench-data refs.
Use only commits before 01:19:33 UTC, the first C protocol. Resolve
the two original pins and the selected blobs locally. In an isolated
mirror of these refs the following generates the search input.

```sh
git rev-list --all --before=2026-12-20T01:19:32Z | sort > "$work/before"
{
  cat "$work/before"
  echo '^6efb039ecb2ed8d5ecc57b51a078aac3f16a36de'
  echo '^9ebec124a36cfb0286d43742515f06863ea182af'
} | git rev-list --objects --missing=print-info --stdin > "$work/extra"
GIT_NO_LAZY_FETCH=1 python3 -B "$src/sources/branches.py" "$work/extra" "$work/matches"
```

Here `src` is the absolute path of this probe and `work` is
a scratch directory outside the checkout. The 26,123 commit IDs
in the dated list include shared histories. Exclude generated
deployments, combined language-model exports and operational state
from the search. A blob referenced by multiple paths only contributes
once. SHA-256 of the sorted selected blob IDs, one per line with
a terminal LF, was
`e5bd7330929da460afcfe69c583ce54e4f1a61490932809a6b9146ef02642f81`.
The date filter does not restore deleted refs. The fingerprint lets
a later rerun identify changes in coverage.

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

## Replacements after searching the preserved branches

I searched the same 41,182 distinct versions for the five proposed
operations in [the extension](../extension/README.md). The counts
below are text matches in the leads files, including earlier revisions
and incidental terms. They are not independent experiments. I also
checked the stop register and frontier evidence for 23 additional
phrases, including "thin ordinal", "length bias", "contiguous ranks",
"plant anchor", "aligned commit" and "defer suffix".

| ID | Leads | Status | Closest precedent and difference |
|---|---:|---|---|
| P4 | 26 | New | The December 8 exchange mentions retained-rank epoch checkpoints in a queue space budget. FlatQ saves 256 live cursors per crossed epoch. #3493 carries one ordinal per thin record. P4 instead samples a **record** count at each thick emission and reconstructs the last safe burst bound from those samples before scattering. |
| I4 | 56 | New | The November 20 NSPC prototype already put a length minus one on a finished edge. Here it encodes an operand on the live splice tape so one OR and comparison accept exactly two inline lengths. Empty and escaped operands retain their special treatment. |
| W4 | 81 | New | The sorted byte bucket is contiguous in F by definition. The test concerns the *values* written to its queue, in the retained L order. Two endpoints and the count jointly certify the implicit queue and remove all its positions. |
| V5 | 162 | Related | [#1057](https://github.com/lmmx/mibz2/pull/1057) tagged regularly spaced anchors after normal wiring. Choosing during wiring from the first singleton in each window avoids the readback but still uses a similar sentinel representation. Excluded conservatively. |
| R4 | 117 | New | The streaming entropy reader defers compressed input. December 19 V4/V6 salvage pre-hit state. R3 postpones a vector reduction. R4 finishes the reduction and leaves only the already committed table tail in place for a subsequent CRC call. |

The five excluded historical controls are P1, I1, I2, I3 and R2.
The focused 24 therefore have **17 with no precedent found and seven
related designs**. The complete 29 include these 17, nine related
designs and three repeats. None of the five new paper tests changes
the recorded order in which the two decoder trials were chosen.

## From each obstruction to a new pairing

Retrospective index into the [exclusion audit](stops.tsv), the
[first designs](../designs.md), the [five additions](../extension/README.md)
and their [measured counts and prices](../extension/results/ranking.tsv).
The first column is the line **in the audit**, whose first field gives
the original register lines. The third column asks which changed
condition is worth testing on the full decoder. Each pairing is one of
the 17 for which no matching mechanism was found. Several old limits
motivate the same experiment. This mapping does not count them as
additional proposals or reopen earlier verdicts.

| Audit line | Pairing | Test enabled by the new control or the changed representation |
|---:|---|---|
| 2 | P2 | Split MTF can emit byte-only singleton spans with exception offsets. The first pass can drain an ordinary u16 queue after batching just the units. |
| 3 | M2 | Four consecutive front swaps undo one another. Count those short packets directly in the emitted symbol stream and preserve the last width. |
| 4 | I4 | Keep the V6b recurrence and encode both live lengths so an OR and one threshold test can guard a splice. |
| 5 | V1 | Locate the possible cache win on low-to-high edges. Compare the cold extreme with mean hop prices and charge all destination probes. |
| 6 | H4 | The pool can reuse the preceding complete decoding table if its signature matches. Test both sequential and ten-block handoff distances with no extra rendezvous. |
| 7 | W4 | Avoid extra strips altogether. A full contiguous byte queue can be reconstructed from two endpoints, so count entire qualifying queues. |
| 8 | P4 | The width limit still controls admission. Captures at thick emissions could extend the next safe burst through thin records without raising that limit. |
| 9 | S2 | P6 already handles large copies. A dictionary tail guard can buy a forward final vector if the destination has enough room. |
| 10 | H1 | Restrict a two-table root to one outgoing slot, then charge its construction for every distinct selector transition. |
| 11 | R4 | Fused settlement still leaves a table tail. Preserve verified endpoints and ask whether two table updates can become one. |
| 12 | V2 | Change the physical rank inside complete epochs as both endpoints are born. Charge cuts and inverse addresses and count conflict misses. |
| 13 | H3 | Keep every input and output operation. The root can expose a sign mask in the existing byte tape while the worker still decodes each symbol. |
| 14 | M1 | Only the split worker can spend a no-thick certificate here. Retain every other route at full price. |
| 15 | P3 | Replace high bits by per-bucket page changes. Count the restored split points directly when the wire consumes that stream. |
| 16 | H1 | A selector boundary certified by the scan fixes the incoming tree and the last outgoing symbol. No speculative starting state is needed. |
| 17 | W1 | Make the three width dispatches separate loops and require the same sign in two builds. The target is work at seal and wire, with no CPU dispatch. |
| 18 | S3 | Reuse the output buffer and accumulate a spelling bound while chasing. Count each page guard it could replace without credit for zeroing. |
| 19 | M1 | The bitmap can rule out a thick interior for a complete word. Charge the mask on every word and retain the cross-word tail check. |
| 20 | V1 | Preserve the number of live lanes. A low predecessor can provide a nearby slot to the writer of its high successor. |
| 21 | W4 | Replace a directory with a certificate based on two endpoints and the already available per-byte count. |
| 22 | R3 | Keep the bulk fold. Carry unreduced registers only across adjacent clean calls and count the reductions displaced at real seams. |
| 23 | S2 | Use dictionary order to supply readable rounding slack. Charge the conflicting output edges on actual PB6 calls in visit order. |
| 24 | I4 | Empty words retain their special code. A one-based atom table frees the biased length field for the common nonempty splice. |
| 25 | S3 | Accumulate one local bound per chase page and charge all shadow length reads before crediting preflight. |
| 26 | W1 | Exploit the stream of thin positions and saved per-byte epoch cursors. Resolve the high bits in the producer before splitting by width. |

For induction in particular, the old terminal work in I1 and I3 is
a poor guide to the hot branch price. I4 targets a fact the
splice actually reads twice. It saves too little after paying for
the new field convention. For the CRC questions, R3 carries vector
state and R4 carries committed bytes. Their costs and failure modes
are separate from R1's dictionary signal.
