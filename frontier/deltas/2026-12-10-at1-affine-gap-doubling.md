claim: permutation-product-discovery--at1-gap-affine-doubling
by: codex
outcome: done
evidence: research/at1-gap-affine-doubling; frontier/atlas/products/2026-12-10-at1-affine-gap-doubling.md; research/permutation-product-probes/at1-gap-affine-doubling/README.md

**What changed:** a run-only stdlib checker for direct forward/reverse partial-map doubling, constant and affine distance labels, exact tuples and separate cost ledgers; an extracted pinned marked-gap baseline; all 61,837 primitive binary<=14/ternary<=9 per-word counts; Fibonacci, de Bruijn and explicit unary/two-run families; proof and receipt. No production or T95 edits.

**Result:** exact on all 61,837 words and five focused tests. Affine distance rescues unary-tail storage but not complete source membership: T_m=a^m b a^(m-1)b has two runs and alternating reverse-distance increments, forcing Omega(n) affine pieces. At n=2049 the two maps have 2050 pieces and 8204 intersections; the selected source itself has an O(1) arithmetic answer. On Fibonacci n=1597, marked gap elimination takes 28 contractions against 6396 doubling intersections. These are distinct logical units, not timings. The required seven-row trace copies six bytes; positions are not next-head queries.

**Next:** preserve sparse source marks in the existing 09:45 unit-port batching investigation. The scoped representation obstruction is complete; no new implementation or queue obligation. T_{k,L} remains unmeasured because the supplied source does not define it. Absolute source addition is modulo n unless the writer explicitly splits wraps.

**Validation:** exhaustive scalar ψ/tuple/true-prefix checks, independent direct-gap tuple checks, focused unittest suite and git diff --check. Local frontier check initially saw sparse-checkout omissions; exact premise files were hydrated before the final check. Exact source/result hashes are retained in the probe directory.

**Effort:** approximately one active hour within the two-hour bound, no workstation spend.
**Incidents:** none.
**Utility:** 3 | proves why a full affine coordinate table is a different, more expensive product than sparse placement.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the two-run modular family gives a linear representation obstruction while its one selected source has an immediate arithmetic answer.
