# Directed capacity check after the main screen

The entry reservation and final size are not quite enough to rule out
doubling an arbitrary incoming capacity in S. The shipped AVX2 kernel
can fall into unrle_scalar for a suffix with fewer than 480 inverted
bytes. The scalar code reserves the **inverted remainder** even if
that suffix contracts. A preceding expansion can have consumed all the
entry headroom. Check this separately without changing frozen binaries.

Construct 48 members with 250 equal bytes first, then 700,000 literals
and finally 60 runs of four. Hand back exactly the decoded size. Expect
S can double 33.6 MB to 67.2 MB even though all output fits. Compare
fresh release, S, F and R, unlimited then under 64 MiB virtual. Check
bytes against the original member at each position. Preserve any abort
where the release succeeds as a disqualifier for that implementation.
No speed result here. If observed, try an explicit extra 96 bytes in
the exact-plan reservation for this scalar tail. A suffix of length r
can contract by at most floor(r/5) and r < 480. Other architectures'
scalar entries have shorter tails or no prior expansion. No change
to unsafe code. A repair cannot inherit earlier timing or test passes.

## Result and follow-up

As predicted, both layouts double and the 64 MiB cap kills S and F.
Release passes. R passes with a 55,189,029 byte reservation under the cap,
but can still reach S's exact plan when try_reserve_exact fails. Check
both repaired variants separately with the directed case. A request for
96 extra bytes when the block fits exactly can itself require growth.

R can successfully speculate, leaving too little address space for the
next block's scratch. Check that risk independently on a compressible
899,400-byte literal member followed by two 7.94 MB text members, starting
with a spent Vec exactly the size of the full output. Linux RLIMIT_AS
48 to 72 MiB, 1 MiB steps, plus unlimited. Predict a possible band of
failures for R near the first successful speculation (roughly 55–65 MiB).
Use the same failure rule. This exercise has no performance score.
