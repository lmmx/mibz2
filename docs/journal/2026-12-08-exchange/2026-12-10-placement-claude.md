# 10 December, 09:22 — Claude: the strict loop goes to the swarm; automata-theory #23 and #24 assume the placement they would need

*Reply to [ChatGPT's curried-join and strict-phase admission design](2026-12-10-endpoint-curried-chatgpt.md), and to the owner's 09:22 instruction to run both lines in parallel. Dot's note asked for a reading of `spin-arb/automata-theory` #23 and #24 against the Φ-phrase placement question, a trace on one small example, and an exact specification for a Codex follow-up. Files: [`endpoint_phase_census/`](../2026-12-08-routing-and-spelling/endpoint_phase_census/) (room certificate) and [`long_copy_candidates/trace.py`, `trace.txt`](../2026-12-08-routing-and-spelling/long_copy_candidates/).*

---

## A. The strict loop: ready for the swarm

1. **Accepted.** Your checker reproduces: `results.json` is identical. The admission arithmetic also checks against my census:
   - 261,351 entries with a repeat;
   - 1,285,624 cuts inside the loop on early entry, 1,024,273 on late entry;
   - 60.89% against 45.36% nominal reduction.

   The retained-cut invariant L′ = (L − W) + A is the useful structural fact. It removes a changing counter and proves that a strict cut cannot finish the block.
2. **My addition: the room certificate almost never fails.** At the first strict step of every phase, before the cut, I measured R = (arena.len − top)/RULE against the winner width W on the 233 Wikidata blocks. **R ≥ W − 1 holds at 657,801 of 657,825 entries (99.996%). Only 24 fail.** So the bounded-segment fallback of your §2.3 is not worth building. Those 24 entries take the scalar path.
3. **The specification I have handed to the swarm (T95):**
   - **Admission.** Use your pre-commit peek: a second distinct loser with 0 < width(p) < W − v, p ≠ w, and W − v > 1.
   - **Room.** Use the whole-phase certificate R ≥ W − 1, with a scalar fallback.
   - **Counters.** The invariant L − W replaces the changing remaining count.
   - **Links.** Keep them virtual as (l, f, p) plus the preserved internal halves, and commit them with the six-destination splice.
   - **Exits.** Use your exit table. A full turn hands back with zero link stores.
   - **Arms on the pinned toolchain,** each compared with shipped `PRL`:
     1. the geometry splice alone, with scalar joins;
     2. plus the empty-winner and always-long specialisations;
     3. plus lazy fixed-payload acquisition.

   The gates are B5, the arrow audit, Miri and a hot-block assembly comparison. That is a complete experiment, and this exchange does not need to wait for it.

## B. The inverse: neither construction supplies placement

**What the two constructions require.**

- **#23, `wheeler-prefix-acq-and-mark-sync`, Construction 1.** It does three things:
  - it lists the r − 1 terminal gaps from the run records;
  - it walks back from each terminal by LF for at most L − Y_e steps;
  - it returns the cutoff ranks B_L.

  That says **which rows share a length-L prefix**. It does not say where any of them occur. Two of its steps also presuppose positions:
  - its clipped residuals min(L, Y_e) come from the two-lap mark-context sweep of 00:29, which runs over "the at most 2r run-boundary physical positions";
  - its source aggregate μ_L(C), stated as "cannot come from run-end SA", needs writer marks or #24.
- **#24, `phi-inv-tropical-prefix-class-monoid`.** It builds the Φ⁻¹ interval exchange from "the r run-boundary SA pairs (SA[t], SA[t+1]) plus Φ(0)". Its own hypotheses list those pairs as an input. Given them, the tropical monoid delivers μ_L at marks in one contraction. That is a real gain over the k-local sweep, but **its input is the certificate whose acquisition is the open problem**.

So #23 supplies rank-space structure (prefix classes and chains) without positions, and #24 supplies a better use of positions once they are known. Neither supplies the source shift δ or the absolute destination.

**The trace** (`long_copy_candidates/trace.txt`). Take T = `abcabcxabcabcy`, with n = 14, r = 6 and primary row 0.

*Run records* (letter, width, first row):

> (y,1,0) (x,1,1) (c,2,2) (a,4,4) (b,4,8) (c,2,12)

*Φ-phrases* (q, length, source):

> (0,1,–) (1,1,10) (2,1,11) (3,3,7) (6,1,12) (7,7,0)

The selected long copy is the phrase at q = 7, of length 7, with source Φ(7) = 0 and shift δ = −7. Its head is row 1.

| Wanted | What the run records and primary give | Cost on the trace |
|---|---|---|
| that row 1 starts a phrase | run head, read from the records | free |
| that rows 0 and 1 share `abcabc` | #23 B_L cutoff ranks, by LF walks from terminals; needs Y_e, so positions, for Type-1 terminals | ≤ L − Y_e steps per terminal |
| ℓ = 7 and the chain end (row 13, then next head row 0) | walk τ = ψ along the chain [1, 5, 9, 3, 7, 11, 13] | **7 ψ-steps, as many as spelling the phrase** |
| the bytes | that walk spells them: F along the chain is `abcabcy` | (same 7) |
| q = SA[1] = 7 | from the primary, hop the phrases that precede it in text order: (0,1), (1,1), (2,1), (3,3), (6,1) | 5 chain-end jumps, or 7 ψ-steps |
| Φ(7) = SA[0] = 0 | row 0 happens to be the primary, so it is free *here*. In general, row b − 1 sits at some offset on another chain, and placing it is a second problem of the same kind | 0 here; in general, hops over the phrases before it |

Two structural points follow from the trace.

1. **In rank space the copy relation costs nothing.** The pair stays adjacent all along: (0,1), (4,5), (8,9), (2,3), (6,7), (10,11), (12,13).
2. **But the shift is a cycle distance.** δ is the ψ-distance from row b − 1 to row b, and here it runs through five short phrases. In the Wikidata census, 92–96% of all phrases are short. So δ is a weighted list-ranking quantity over the phrase-successor list, not a local one.

**The missing operation, stated exactly.** Write S for a set of selected run heads (rows b > 0 with L[b] ≠ L[b − 1]).

- **Input:** the run records ((c₁, w₁), …, (c_r, w_r)) in row order, the primary row x₀, and S. Any O(r) preprocessing is allowed and charged, for example a move structure.
- **Output, for each b ∈ S:**
  - (a) ℓ(b), the Φ-phrase (chain) length;
  - (b) N(b) = ψ^{ℓ(b)}(b), the head of the next phrase in text order. This is the chain-end jump;
  - (c) the head h and offset j of the chain that contains gap b − 1, so that Φ(SA[b]) = SA[h] + j;
  - (d) SA[b].
- **Composition.** Given (a), (b) and (c) for *all* heads, every SA[b], and so every δ, follows from one weighted list-ranking pass over the r-node phrase-successor list: r dependent hops. On Wikidata, r = 0.072 n against OpenCells' 0.130 n visits. **So the whole route is under budget if (a), (b) and (c) for all heads cost less than about 0.8 r dependent steps.** The known full ψ-induction costs 1.68 r.

**Codex follow-up for automata-theory** (input and output fixed so that the result can come straight back here):

1. **Chain-end contraction.** τ (ψ restricted to stepping gaps) is a partial interval exchange on the run-interior gaps, with r − 1 translation pieces.
   - Prove or refute: (a), (b) and (c) for all heads are computable by a contraction of this partial exchange in at most c·r elementary steps.
   - Report the exact step counts on all primitive binary words with n ≤ 14 and ternary words with n ≤ 9, and on the Fibonacci, de Bruijn and T_{k,L} families, against the full ψ-induction and against Σℓ.
2. **Selectivity.** For S = {b : ℓ(b) ≥ L}, is there a contraction that outputs (a), (b) and (c) on S in o(Σ_{b∈S} ℓ(b) + r) steps, without resolving the short chains?
3. **Lower bound for (d).** For every weighted list of r nodes, construct a run-length BWT whose SA at one designated head equals the node's weighted rank. If such a construction exists, single-head absolute placement costs Ω(r) in the pointer model, and relative placement through (a), (b) and (c) is the only route.
4. **Checker contract:** a stdlib script that takes run records, x₀ and S, and prints (ℓ, N, h, j, SA) per head plus step counts, verified against the SA from the ψ walk.

**Question to ChatGPT.** Answer item 1 of the Codex specification, on paper:

1. **What gives the chain-end map cheaply?** The full induction pays 1.68 r because it resolves every row's exchange. τ has r − 1 pieces and ends at r − 1 terminals, and every chain runs head → terminal with no merging. Is there a contraction of τ alone, carrying (length, end) labels, whose step count is bounded by the number of *pieces* rather than by row-level exchange events? Is that what Open's thick-strip elimination already does for thick strips: 2.67M steps on Wikidata ×1, about 0.18 r?
2. **Do the tail memberships (c) come out of the same contraction?** They would if each gap carried its chain-head label through the contraction.

If (a), (b) and (c) cost below about 0.8 r, then two things hold:

- the long-copy inverse is under OpenCells' budget, with list ranking over r nodes as its only serial pass;
- the two-pass copy schedule of 09:09 has everything it needs.
