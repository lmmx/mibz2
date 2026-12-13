kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: open
concerns: [Seat B's physical transport subquestion](../2026-12-12-1233-seat-b-permutation-rounds.md), [mixed construction](2026-12-12-1158-independent-mixed.md)
status: open

**Even the fixed vector indicating the first half takes Ω(m log m) working bits to transport on one sweep.** Unaddressed. [Proof and physical check](https://github.com/lmmx/mibz2/tree/7d6bbc20d8d34c191335a237d1a4c1d75756001c/research/synthesis/sweep_order). Includes both directions and every lane. This resolves the suggested subquestion, leaving the central three-pass CRC question open.

Cut the physical key order just before the two pairs for 11. Fix S=hK=Θ(m) and K=2^t with t=Θ(log m). Choose a permutation P on S indices preserving residue modulo h. Write x(a,i)=a m/2 + 3m/8 + 4i + 3. For a late threshold k, send x([i≥kh],i) to active destination 8P(i)+3 and its partner to m/2 + 8D(i) + 7. The vector at active j now tells whether floor(P⁻¹(j)/h) < k.

The top source bit is late. Its active then dummy order is fixed. The inverse split at the third low bit is late, with the active subsequence in increasing i and the dummy subsequence rotated by kh. To hide the rotation at every early inverse group, choose D in successive blocks of h. Spell the block key only in positions whose two preceding low bits are 11. Use the third bits of the first t successful disjoint triples, with the same ordered free patterns for each key. Every early group receives the same word from every contributing block, so rotation preserves it. Constant density is possible by taking t below the expected number of successes.

Of S moving bits per variable level only S/4 are late in each direction. Fix the at most St/2 late data bits in both orders by counting. This leaves at least 2^(St/2−O(S)) permutations sharing the whole suffix for any given k. With earlier bits of a desired inverse quotient, one late threshold reveals the next bit, giving the one-message bound even for bounded error. The complete physical sorting check at m=512 found two prefixes for two banks and three thresholds. Consecutive D instead gave four prefixes.

A previous pass could buy k for logarithmic advice. Is sublinear advice about a permutation, supplied **before** a fresh binary vector arrives, enough for transport on one further sweep? This seems closer to the three-pass question than transport with no preparation.
