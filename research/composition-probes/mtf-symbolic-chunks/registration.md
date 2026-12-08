# Symbolic MTF chunks: frozen exploratory contract

Claim: decoder-composition--mtf-symbolic-chunks

Source reference: src/mtf.rs at ad5d4003aab95d05926a871748a2597140918b56.
Current paired decoder model is stale; its renewal is held. This does not price a
current decoder gain. No Rust compiler is installed in this checkout runtime.

Question: rank operations commute with renaming an incoming MTF alphabet. Can
chunks decode once on symbolic indices, compose final permutations, and map output
without replaying MTF? Include RLE2, exact ordered errors and byte counts.

Two prospective representations: dense symbolic bytes followed by translation;
and symbolic (index, repetition) packets, mapping before expansion. The latter
avoids an extra expanded-byte mapping pass but stores descriptors. Both pay a
serial validation/packet planning pass, chunk construction, prefix composition,
output expansion/mapping and counts. No work is treated as prebuilt.

Scope: a reference operation after a scanner has validated symbol ranges and EOB.
Match mtf_scalar's RunTooLong/BlockTooLong precedence, output and byte counts on
success. On failure no partial output is exposed: errors match, partial mutable
scratch is outside the contract. Invalid post-scanner symbols are explicitly
rejected rather than modelling Rust's out-of-bounds panic. Alphabet size 1..256.

Before data, decision rule: retain the operation only if an algebraic argument
and exhaustive small streams/all chunk sizes agree with a direct independent
scalar loop, including run/block overflow and nontrivial initial byte mappings.
Report a counterexample if it fails. Record explicit work/storage formulae;
Python timing is a diagnostic of this reference only, never a Rust/i9 claim.
A scoped implementation obstruction or exact reusable operation completes this
investigation; production wiring or an i9 recipe is outside its authority.

Budget: 75 minutes wall from 16:08 UTC, <=120 seconds per test/benchmark process,
<=200,000 short exhaustive cases and 8 deterministic synthetic timing families,
7 alternating paired repetitions each. No workstation, package installs, unsafe
code, production edits or additional agents. Stop a timing family if it exceeds
the process budget. Seeds and complete raw results are retained.

## Control repair before the second diagnostic

The first diagnostic at 32422ecae8 used Counter(output) in the scalar reference,
while src/mtf.rs increments counts as it emits each literal/run. Its one-run
apparent advantage therefore includes an avoidable expanded-byte count pass.
Retain measurements-v1-counter-control.json in full; do not use it to price
the mechanism. Correct the scalar control to update counts in the loop, rerun
exactness, then repeat the same eight families, seven rounds and original
remaining budget. This is a control repair, not a changed acceptance rule.
