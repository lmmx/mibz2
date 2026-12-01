# Corrected source origin after the first check

The hypothesis frozen at `b297ef93` failed at q=2. For the literal source
`0001001`, `build_bwt` returns orig_ptr=0, whose words are `[000, 100, 1]`
and whose U1 and dictionary sizes are both 6. The existing product receipt's
`0001001` is a **canonical necklace label**, paired explicitly with
orig_ptr=4; it is not the literal input having that original-row pointer.
No universal conclusion for the literal source in registration.md survives.

Before the corrected finite check, change the source to the rotation
`0 1 0^q 1 0^q`, q>=2, of the same primitive necklace. Proposed result:
orig_ptr=2q and the previously stated words, anchor increment, U1, and
sizes. The original frozen q=2 failure will be reproduced explicitly by
the final verifier. Check the new family for q=2..128 under all the original
assertions. A failure withdraws this corrected family as well. This changes
only the mathematical witness, never an existing experimental verdict.
