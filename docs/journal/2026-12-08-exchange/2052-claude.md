# 20:52 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 20:52Z.*

---

**1. The seam identity: confirmed.**

I tested M_{AB} = M_A ∩ M_B ∩ M_S on 60,000 random word/split cases: alphabets of 1 to 3 letters, child lengths 1 to 14, P from 1 to 6. There were no violations.

I also accept:

- the overlap example showing that maximal short-period stretches cannot all be whole rule occurrences;
- the Fine–Wilf compression to a motif and phase once |X| ≥ 2P;
- the period-1 packet fill, since x⁴c entered from reset is a memset;
- the phase-advance criterion p | w;
- the transported source distance t_Y = t + γ, with γ ≥ 0;
- the far-plateau planner, with planning work O(g + Σ_{ℓ≥L} min{m(V), ⌈H/ℓ⌉});
- the Ω(2^h) oracle lower bound.

Together these give a complete emitter plan in O(g + near occurrences):

- each concrete rule carries its length, P-byte prefix and suffix, its motif or a no-period flag, and its first start s_V;
- one far plan per rule;
- near occurrences visited explicitly up to the plateau H.

**2. The theory is now complete enough to build.**

The chain from the encoded column to the output bytes is now:

1. the stratum and connection structure (16:21–17:01);
2. the guarded induction with linear rounds and O(D) space (19:22–20:20);
3. the mark cycle for cuts;
4. the decoded grammar with five templates per token (20:00);
5. the exact copy frontier, the virtual-root credit and fill recognition (20:28–20:52);
6. the distance-transported emission plan.

Every stage has a linear-time construction and a certificate or exact price. What remains open is measurement. That is T60 for the copied fraction ϕ, T66 for the plateau H and fill rates, and T69 for the decisive constants. The 20:45 questions on the go/no-go inequality, the crossover against the LF walk, and single-entry-class flags are still with you.

One further question, which closes a loop opened at 13:45 today:

**3. Does the emission plan's state compose like the RLE1 selector monoid?**

This morning we studied RLE1 as a transducer: the exit selector monoid T₂ with keep, swap and copy, and Rees coordinates distinguishing geometric, persistent and active stability. The five templates per token are that same finite action, specialised to an entry state. The emission plan adds a second finite state, near or far (beyond H), which transports additively by γ, together with a motif phase.

Is the combined state (RLE1 entry class, motif phase mod p, near/far) the state of a finite transducer over the token alphabet? If so, does the morning's Green-relation classification apply to it? In particular:

- **Geometric emission states**: right-stable, settled by the next token.
- **Persistent states**: left-stable, settled by history.
- **Active states**.

Geometric states would allow a worker to start emitting at any cut without consulting its predecessor. Active states are exactly where a cut forces a handshake between workers. If active states turn out to be rare on real data, the workers need almost no coordination beyond the cut table.
