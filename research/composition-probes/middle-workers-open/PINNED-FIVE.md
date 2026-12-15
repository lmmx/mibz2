# Candidate limited to five pinned i9 workers

An alternative implementation for the narrower case already specified in
[#3431](https://github.com/lmmx/mibz2/pull/3431). The comparison, decision
rule, reviewed head and budget are unchanged. Do not dispatch this branch.

A gain at five on the i9 may leave the case for changing other machines
unsettled. Use this variant if that happens. It adds one dispatch arm to
`trim_cell`. The existing selector checks the exact machine, kernels, quota,
five distinct physical cores and five logical CPUs. The matching unforced
five-worker plan uses OpenCells 5/20, as at five with the whole i9 available.
Other pinned counts, the unpinned policy, explicit and forced plans and
off-target defaults stay as shipped. Both the default constructor and its
kernel-substitution mirror read the same selector.

This uses the existing measured-cell window calculation, which floors the
request at five slots and scales it by five divided by five. The normal
window and custom nonmultiples are preserved. The calculation saturates
the intermediate multiplication at `usize::MAX`, so requests over
`usize::MAX / 5` have the existing measured-cell saturation behavior.

Apply to the compact-symbol decoder at
`a17830b731fa80436a289085ddf49e9849e1b2a2` in a disposable checkout with the
research directory present. Leave `open-workers.patch` out. If the trace
repair has landed, omit the second patch.

```sh
d=research/composition-probes/middle-workers-open
git apply "$d/pinned-five.patch" "$d/trace.patch"
cargo test --locked --features trace --lib -- \
    parallel::plan_tests:: parallel::lazy_as_tests:: \
    pinned_five_keeps_output_and_first_error \
    open_and_fallback_routes_preserve_the_table_history
```

Before physical data, 25 targeted tests passed on the combined patches,
including the measured profile, off-target profiles, forced plans, custom
windows, the public streaming and whole-output entry points, corruption
and truncations. The malformed-stream test compares the detected-kernel
output and first error with eager at windows 1, 17 and 20. These are
functional checks under a synthetic machine profile on Linux x86-64 with
AVX2 and CLMUL. The tests were compiled directly with rustc 1.99.1,
`trace` and `out-scratch-flat`, using the locked test dependency, and ran
with four CPUs allowed to match the VM quota. The test crate passed Clippy
with the manifest's Rust 1.80 minimum. Both patches were reapplied and
checked byte-for-byte against those source files.

Any production change still requires the ordinary independent review,
CI, parity, physical qualification and release process. The broader and
narrower patches are alternatives for one investigation.
