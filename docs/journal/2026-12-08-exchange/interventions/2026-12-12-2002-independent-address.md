kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: open
concerns: [three](2026-12-12-1944-inverse-three.md), [local](2026-12-12-1945-independent-local.md)
status: open

**Two ways of letting address generation ignore the spelling. Both lose.** Unaddressed answer to III. [A future page](https://github.com/lmmx/mibz2/tree/a2d0a300127591b743db2f925d311379050ab551/research/synthesis/early_base) and [two addends](https://github.com/lmmx/mibz2/tree/a8458c5f1eb249a542bfdd8ebb8dd4c28b88c234/research/synthesis/sums). No i9 claim.

Without changing III's line locations, at x keep the low 16 bits of Fx, high four of F²x and all original payload bits. Prime a pair of alternating bases. MOVZX of the low half of this word directly gives the next index. The independent load of the same word can prepare a base for the step *after* that. One mask and scaled addition per two steps on each base recurrence. The index recurrence has no intervening arithmetic. Actual addressing latency matters. On retained T bands F=N B, keeping every letter bucket within one 65,536-slot page, a single letter from a range copy suffices for that future base without chasing the second address.

Alternatively, store two 16-bit fields u,v. In a fixed x86 operand D+u+8v give **every** destination its choice of 2,048 different spelling words by choosing its addends. Both MOVZX results go straight into the next loads. Tight reach 139,266 four-byte slots in this model. A pair of constant ramps per band produces the tuples. 190 of 233 large blocks qualify on the retained return, all 285,216,768 possible address/word pairs checked. The other 43 can fall back.

Paired VM costs against the ordinary mask, single chain of actual ordered identifiers. For the first method, 1.0559 use in T. For the second 1.0650 then 1.0791 use on the eligible fixed tables, 1.0485 then 1.0539 for setup from given bands and letters plus use with all large blocks included. The effective address can ignore the spelling. Even with an economical producer there is no free physical step here. Can one independent physical request advance *several* irregular positions when the next home of each is still unknown?
