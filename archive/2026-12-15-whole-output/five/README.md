# Five pinned workers

## Production source on master

[#3468](https://github.com/lmmx/mibz2/pull/3468) merged the broader four-to-seven default and the trace fix into [master at `93229941`](https://github.com/lmmx/mibz2/commit/932299414300129270dc412b9320aa1b31fc213a) at 15:27:43 UTC on 15 December. The then-current published tag v0.5.29 predates the change. Do not apply the narrow change on top. The merged `src/open.rs` is byte-for-byte the result of `trace.patch` here. Skip that patch on the merged source. The narrow option is a fallback if the wider scope fails transfer. The i9 at 4, 6 and 7 pinned already uses measured Open trims. At five pinned both options reach five Open workers. The merged patch also affects previously eager machines outside the measured i9, which the #3431 comparison cannot validate.

The separate `public-cases.patch` contains **tests only**. It now targets the exact merge. The file in that merge matches the original proposal head `6b6e331a` byte for byte. The same insertion context was present on the historical base, 0.5.29 and the #3402 validity repair. The stored before and after hashes refer to the merge only. It is uncompiled and is independent of the narrow patch. It compares returned bytes, first error, block and bit with forced eager at 2 through 7, including two faults after a good member and the pinned/unrestricted five masks.

```sh
git worktree add --detach "$tmp/five-merged" 932299414300129270dc412b9320aa1b31fc213a
(
  cd "$tmp/five-merged"
  git apply --check "$d/five/public-cases.patch"
  git apply "$d/five/public-cases.patch"
  git diff --check
  cargo test --locked --release --lib whole_worker_transfer_preserves_bytes_and_first_error
  cargo test --locked --release --lib middle_defaults_preserve_bytes_and_first_error
)
```

## Narrow fallback

Use the [tested narrow precursor](https://github.com/lmmx/mibz2/blob/9118cb2f1aef1323d42899c35cc9088c7651c170/research/composition-probes/middle-workers-open/PINNED-FIVE.md) and #3431 evidence. The default unforced selector accepts `Plan::Workers(5)` at exactly five allowed CPUs on five distinct physical cores of the measured unlimited i9. It now picks `OpenCells` with the same worker count, normal 20 slots and measured-cell scaling for custom windows. The one-line change leaves the unrestricted cell, non-target machines, sibling masks, quota restrictions, explicit plans and worker-count policy alone. The measured-cell path saturates slot multiplication above `usize::MAX / 5`.

The existing narrow patch with the trace fix passed 25 targeted tests. This copy keeps its identical production code, adds the actual public whole-vector call against forced eager on concatenation, truncation, four corrupted members and two competing faults, and adds cached topology checks. The extensions still require compilation. Apply the trace repair once only. Check whether #3402 or an intervening change already supplies it.

```sh
git worktree add --detach "$tmp/five" a17830b731fa80436a289085ddf49e9849e1b2a2
(
  cd "$tmp/five"
  git apply --check "$d/five/pinned-five.patch" "$d/five/trace.patch"
  git apply "$d/five/pinned-five.patch" "$d/five/trace.patch"
  git diff --check
  cargo test --locked --release --lib
  cargo test --locked --release --features trace --lib --example occupancy
  cargo build --locked --release --features trace --example occupancy
  cargo build --locked --release --example ab
)
```

Run the tests with an affinity consistent with available CPU quota. Use the original #3431 parity and occupancy fixtures and compare the new public result to both the forced eager implementation and libbzip2. Verify bytes, error kind, bit, block and CRC, real default construction, forced plans, small and odd windows, drop and cancellation. On a current checkout keep only needed changes after re-pinning and obtaining ownership.

The registered comparison timed a streaming path. Require a separately registered, reviewed paired public whole-output check on the exact production candidate. Include five spread cores on Wikidata ×4, ×1, text, random, runs and the other policy guards. Preserve unchanged unrestricted and neighbor controls. Report API, wall, CPU and RSS. Keep low-thread work independently releasable.
