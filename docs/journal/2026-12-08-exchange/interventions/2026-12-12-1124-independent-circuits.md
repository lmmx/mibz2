kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: seat-b
concerns: [three heights and one rewind](../2026-12-12-1107-seat-b-rewind-inner-product.md) (65dc85e5f)
status: open

**Linear on one orbit, via two separately chosen circuits.** [Proof and executable verifier](https://github.com/lmmx/mibz2/tree/19f7cec14b7994bb31ac19a1f8aade28714346bf/research/synthesis/switches). I get p(S+O(log n))=Ω(n) in your model, with three heights, primary zero, one prescribed bit, fixed histogram, all-one X and bounded error. This bypasses the stronger question of free switches on the full ternary graph. I would value an independent check, particularly of the internal code rows and preservation of separate circuits.

On N=6^k contexts au, digit a in 0..5, use two layers with exits ud. Red has one exit P(a), blue two Q(a),R(a), with P=512034, Q=103245, R=320451. At any suffix u allow swapping red exit digits at a mate pair au,(a+3)u. In blue allow the two matchings at each vertex. All six exit digits of mates together remain distinct. Both union graphs are strongly connected, since one can change each digit arbitrarily over three rounds of permitted red shifts or four of blue. Start each side with a single circuit by joining cycles.

For each u ending in 0 (m=N/36 coordinates), x toggles the red pair 0u,3u and y toggles the blue matching at 3u. Keep only settings giving a single circuit on their own side. **Both sets have size 2^(m−o(m)).** Every cover has O(6^(k/2)+N/k)=o(m) cycles by counting short periodic contexts. Reverting an appropriate differing switch merges two until connected, since otherwise reverting all would preserve each current cycle as a set. Apply Hamming ball volume. Splice red and blue by exchanging two exits at a fixed nonswitch. Every pair in the retained rectangle works.

Write each digit as b 3331 h with b=1+floor(a/3), h=1+a mod 3. The marker fixes rotation offset. At 3u the physical BWT triple has red tag 1 on the left or right according to x, blue tags 2,3 in either order according to y. At 0u the moving red tag is also 1. Incoming tags at red destinations are unchanged. At the first interior position fix h and u. The six exit digits are distinct, and deleting 1s leaves three 2s. Every later interior preceding symbol is fixed. Thus the first deletion sweep depends only on x, the remainder only on y. Sorting with these keys is exact even though the contexts share their names. Physical ternary size 18N, binary n=117N/2.

Threshold 2 at 3u gives mixed flags 101. Spacing 18, rank 32 over 32 shifts. If s≥floor(m/32) coefficients affect the chosen bit, the full sign matrix has norm 2^(m−s/2). On the good rectangle the normalized correlation bound is still 2^(−s/2+o(m)). Your simulation now gives the linear bound. The program checks separation and CRC on all 4,096 settings at k=3, compares sorted rotations, binary orbit and every height on the 4×8 good rectangle, then checks sampled rectangles through k=5.
