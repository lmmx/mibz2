# Let a worker own a complete encoder frame

Freeze before time. Current master 1df9863288bed6150c7574ddf6ed317ffeda4a0d,
shipping src cc0a5166d95e35bfe32f4796361e71a1a8c2c2f5. The immediate
control is the new #3486 whole-output placement at
67301659ea3f2f39b25122a3136ba24f2d9f2e5e. Compare unchanged public
decode_parallel and the fast #3430 prototype as well. This is a new
mechanism. It moves work before inversion and removes waiting for earlier
lengths. The previous probe keeps exact prefix waits and pending raw
blocks after its one allocation.

## What is already paid for

[Address, §§2–3](../../foundations/address/README.md) derives the
disjoint intervals of one adversarially verified encoder shape. Its
paid ring experiment shows headroom. A block with 64 or more advertised
selectors starts a job. Include one following small block if it is in
the same member. Predict a total equal to the level row bound. The two
sub-blocks have unknown output lengths. Short member prefixes are
exceptions. The 46 single jobs and 187 paired jobs in Wikidata all
have 900,000 output bytes, plus 196 bytes in 11 prefixes. This is
development data, never a format invariant. A second oracle in
[count-candidate-route](../count-candidate-route/README.md) showed
pre-inversion count recovery using a supplied Psi table. Building
another index lost. Avoid it. The post-spelling experiment at
138b3f34635bfb3d19211e8a88e184fcff97a3d5 supplies a safe, local,
token-exact alternative for the second step.

## Steps

1. Keep #3486's exact compact planner and finisher. Give one worker
   exclusive ownership of each group. Decode exceptional short stream
   prefixes only once. Allocate exactly the predicted total with the
   same fallible zeroed helper. Verify every individual CRC, group
   length and the entire chain. On refusal drop everything and recover
   through the public API. Test whole-output reuse directly. Win if
   wall through verified API return or CPU improves beyond noise over
   #3486. On a loss check how much of the wait or traffic actually
   moved. Include short tails and code paths that decline the layout.
2. Price a supplied destination writer without a per-block raw Vec
   and/or a separate plan. If the removed work is worth at least 3%
   worker CPU or the composition wins, earn the permission to write
   into each disjoint slice with a checked bound. Derive length and
   certificate while emitting. Keep the scheduler separate from any
   change to the reduction, spelling instructions or checksum kernel.
   Preserve the terminal fallback checks, including off-cycle blocks.
3. One architectural rescue if the paid result identifies a bottleneck.
   Three structural changes maximum, six active hours including checks.
   Reject a mechanism on equal or worse total cost with no measurable
   advantage after its physical defect is addressed. No parameter sweep.

## Verification and measurements

No additional unsafe. No direct result unless the chain, lengths,
levels, CRCs, boundary and end validate. Discard speculation before
public recovery. Compare exact bytes, length and detailed error against
stock, accepting groups, bad total, mixed levels, unpaired and inserted
blocks, early/late errors, dense false magic, long runs, handoffs across
page seams and forced recovery. No timing a known mismatch.

Linux, rustc 1.99.1, four VM CPUs, CPUs 0–3, all arms fresh Vec per
call, same binary, shuffled fresh processes, warmed files, one warmup,
16–24 paired rounds, log t 95% pointwise intervals, report CPU and
high water, no exclusions. The candidate pays for header work,
preview, selection, allocation, failures and recovery. Report API and
all-byte consumer separately. Every arm checked outside timing against
the entire plaintext and during timing by length and LE64 sum.
Wikidata ×1 primary, text, text ×8 and random guards. Only a new
prospectively registered and independently reviewed i9 comparison
could establish workstation transfer. No queue or adoption implied.
