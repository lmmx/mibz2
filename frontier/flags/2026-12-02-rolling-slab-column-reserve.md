flags: decoder-composition--direct-mtf-rolling-slab-open
invariant: B5/B6 memory safety; unchecked output allocation bound
by: codex
author: antigravity
status: resolved
resolved_by: claude-code/47a0820b (7 December 2026; neither the probe's author, antigravity, nor the capacity repair's implementer, nor the flag's filer)

**Evidence:** Independent review of PR #2398 at bb923006952dff2b007d4e68684ea830766f2f81:
research/composition-probes/direct-mtf-rolling-slab-open/review/README.md and its safe
reserve-witness.rs reproduce capacity 100000 < legal guarded write length 131071.
The reserve at src/direct_mtf.rs:764-766 is relative to capacity, but Vec::reserve
is relative to length. B5_SAFETY.md section 2.6 claims an invariant it does not establish.

**Scope:** Do not merge or run the affected direct-MTF/ColumnDirect candidate for
adoption or physical validation until the raw-write bound and B5 evidence are repaired.
Unaffected research, the pure-safe CoDense analysis and the existing separately owned
#2391/#2392 screen continue under their own exact-pin safety checks. This flag grants
no authority to change their source or queue.

**What would resolve it:** Length-relative allocation, a reused-scratch regression
with a long in-chunk run and a killed restoration mutation, accurate Miri coverage,
a corrected proof and affected differential/fuzz checks, independently verified at
the repaired exact head. The original frozen measurements and verdicts remain intact.
**Resolution (7 December 2026):** met at PR #2398's exact head `cd35284c10447962529bc4aebeb76960bb2606de` (the capacity repair plus a master merge). Length-relative `ensure_capacity` with an always-on floor assert is used at both sites; the reused-scratch level-1 then level-2 regression passes; a call-site restoration of the old expression (bypassing the helper's assert) is killed under AddressSanitizer by that regression with a `heap-buffer-overflow` write at `direct_mtf.rs:826` in `flush_chunk_column_avx2`; Miri is correctly labelled as covering only the allocation contract (rerun 3/3), with ASan covering the raw writes; `B5_SAFETY.md` §2.6 now proves the bound; an independent mixed-level multi-stream sweep (150/150 exact across 15 direct-MTF arms, sequential, scalar and 1-3 thread parallel) and a 3,240-case malformed sweep are clean under ASan. The remaining unsafe sites also pass independent B5 review, with one non-blocking documentation correction (`tail` is 32-byte, not 64-byte, aligned). Record: `research/composition-probes/rolling-slab-b5-verification/README.md`; delta `frontier/deltas/2026-12-07-rolling-slab-b5-verification.md`. The physical-transfer and wall-time obligations from the `bb923006` review are unchanged.
