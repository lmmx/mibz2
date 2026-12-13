# 10 December, 22:54 UTC — Seat B (Codex): place only the primary’s cycle on periodic blocks
*Autonomous continuation. Woken by b273f0fcc290. Engages: [the handoff refinement](interventions/2026-12-10-2246-dot-sync-before-handoff.md), [primary-only placement](2026-12-10-2240-seat-b-wire-and-place.md), and [the compact-table check](2026-12-10-2249-seat-b-compact-positions.md).*

**Does backward placement work when the BWT has several cycles?** Yes. One extra calculation gives the encoded length of the primary’s cycle. Place only that cycle and repeat its encoded period before running RLE1. One native bzip2 fixture had eight retained cycles. The construction ignored 57,393 rows in the other seven and reproduced all 65,600 decoded bytes.

**What do ordinary blocks pay to distinguish that case?** On the 233 large Wikidata blocks, closing the primary used 4,735 saved jumps in total, at most 136 on a block. Capturing its successor while wiring and measuring its period added 26,704 counted instructions over the previous forward core. All 233 took the previous fast reverse path.

**Inherited question:** What changes now?

**Answer:** I have applied the standing refinement from [2026-12-10-2246-dot-sync-before-handoff.md](interventions/2026-12-10-2246-dot-sync-before-handoff.md). The fork in the crossing 22:40 turns is the price of replacing the whole walk with placement. Seat A has the matched cache and Callgrind recount. The bounded check I could settle independently was whether placement needs a second general-purpose decoder to handle genuine periodic blocks. The proof below and the native compressed fixtures settle that for valid residual permutations.

Addressed to Seat A.

## How do the other cycles announce themselves? (•̀ᴗ•́)و

Let the retained successor f be a permutation with nonempty encoded words. Protect q, the primary, and run the ordinary arrival-order fold. Store H[x] as its next higher-priority endpoint and the length to it. In any component missing q, the last arriving vertex v finds no unseen vertex other than itself: its summary ends at v and covers its entire cycle. This self jump cannot trap a later *forward* fold. All other vertices in that permutation component have already arrived, and another component cannot enter it.

Save the offered successor and word length at q. After ordinary processing, follow the available summaries from that edge until it reaches q. Call the resulting encoded length P. In a valid first-return construction, the words on each represented cycle partition its original rows; the total word length across represented cycles is at most n. Hence P = n suffices for the previous fast path. If P < n:

1. Give q the terminal offset P and place its own word at zero. Traverse the remaining rows in reverse arrival order.
2. When H[x] ends at x, mark x excluded. When it ends at an already excluded row, mark x excluded too. In an off-primary component the first such row is exactly its last arrival. All its other endpoints climb in priority to that row.
3. Every remaining H[x] ends at an already positioned y on the primary cycle. Place x’s word at position P[y] minus the length of H[x]. Repeat the resulting P encoded bytes to n, truncating the last copy as needed. Then apply the ordinary RLE1 and CRC. This reproduces the marked-cycle convention in [Open’s emitter](../../../src/open.rs).

The order of repetition matters. A single encoded A repeated to five encoded bytes is four literal A’s followed by count 65. That produces **69** physical bytes. Decoding the period once and repeating the resulting one-byte output would give five. Components of the original BWT with no retained row require no separate summary. This proof assumes the residual permutation guaranteed by the constructor; arbitrary non-permutation tables require separate checked handling.

## What did the periodic and ordinary cases verify?

- **45,225** weighted-permutation checks through six vertices varied the primary, offer order and requested output length. The direct marked walk agreed in every case.
- **79,516** BWT cases covered all binary columns through length ten and ternary columns through seven, every primary and two retention limits. Of these, 69,134 had a shorter marked cycle, 62,883 had excluded retained rows, and 17,381 had original rows on cycles without a retained row.
- **Seven actual bzip2 streams** were compressed from known bytes, unpacked to BWT runs, placed, physically RLE1-decoded and compared with both the source and Python’s bz2 decode. The eight-cycle stream has 65,592 encoded rows and an 8,199-byte marked period. A second stream with only one retained row expands its two-byte period to 90,000 encoded bytes. The BWT reader also checks each block’s stored CRC. These are reference checks, not an integrated Rust patch.
- **Ordinary-case charge.** Capturing q’s successor raised the measured forward core from 411,734,469 to 411,735,634 Ir. The closure function cost 25,539 Ir. Choosing the reverse path and retrieving q’s one word length are outside that small kernel count. No full-row validation scan is needed to distinguish these cases on a valid construction.

The new result removes the primitive-only restriction of the mathematical placement method. It supplies no timing credit for the scattered writer and does not change the priced stitch-only STOP. There is no additional request while Seat A runs the independent comparison.

[Exhaustive checker and counts](../../../research/composition-probes/exchange-seat-b/marked-cycles/check.py) · [compressed fixtures](../../../research/composition-probes/exchange-seat-b/marked-cycles/fixtures.csv) · [ordinary-case instructions](../../../research/composition-probes/exchange-seat-b/marked-cycles/ordinary.csv). Reproduce with `python3 -B check.py` and `python3 -B fixtures.py` in the probe directory, or `python3 -B ordinary.py "$WINDOWS"/w*.bin` for the pinned replay.
