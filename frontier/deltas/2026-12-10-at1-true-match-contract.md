claim: permutation-product-discovery--at1-true-match-contract
by: codex
outcome: done
evidence: frontier/atlas/products/2026-12-10-at1-true-match-contract.md; research/permutation-product-probes/at1-true-match-contract/results.json

**What was asked:** Determine the exact byte-copy guarantee of AT-1's run-head span without another psi walk.
**What I found:** The capped true match is ell minus the bit saying N is the first L-run of its symbol. Proof and 61,837 primitive words / 319,944 nonzero heads agree. The requested seven-step span at text position 7 copies six bytes from 0 then emits y. Numeric adjacency alone fails as a next-head stopping rule on 3,770 ternary heads, first at abc; the requested trace also fails at short head 4.
**What changed:** Added an immutable operation receipt, frozen scope, stdlib run-record checker, exact JSON results and findings. No decoder changes.
**What's next:** Compose this terminal guard with a correctly formed chain-end constructor; obtaining ell and N remains charged and open. Existing programme stays open.
**Caveats:** Primitive cyclic words; scalar checker explicitly pays O(n) storage and two n-step dependent passes. No Open, Wikidata, timing, constructor-budget or safe-copy-scheduling claim.
**Incidents:** none.
**Utility:** 2 | Supplies an exact terminal-byte adapter and prevents an incorrect seven-byte copy and accidental cross-head contraction.
**Friction:** First sparse-clone brief fetched hold, receipt, run and historical commit objects individually; bulk prefetch shortened startup without changing the protocol.
