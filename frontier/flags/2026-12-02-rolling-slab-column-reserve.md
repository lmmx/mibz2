flags: decoder-composition--direct-mtf-rolling-slab-open
invariant: B5/B6 memory safety; unchecked output allocation bound
by: codex
author: antigravity
status: open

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
