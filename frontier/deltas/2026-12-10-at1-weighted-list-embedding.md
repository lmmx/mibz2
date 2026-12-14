claim: permutation-product-discovery--at1-weighted-list-embedding
by: codex
outcome: done
evidence: research/permutation-product-probes/at1-weighted-list-embedding/README.md; research/permutation-product-probes/at1-weighted-list-embedding/check.py; research/permutation-product-probes/at1-weighted-list-embedding/results.json
verdict: exact growing-alphabet reduction; preprocessing-aware serial lower bound remains open

**Result:** a rank-free O(m)-word-operation encoder maps every positive weighted list of m>=2 labelled nodes to a primitive cyclic RLBWT with n=sum(weights), at most 3m runs and at most 2m alphabet symbols. Every node start is a run head whose SA equals its weighted rank. The proof shows why each emitted last-column group and run head is correct; no weighted ranks are used by the encoder.
**Scope:** this answers AT-1 item 3's realizability question in a growing-alphabet explicit-record model. It does not preserve a fixed byte alphabet asymptotically, exactly m phrase nodes, or prove Omega(r) dependent steps when O(r) preprocessing is allowed. Single-cycle validation and scalar reference construction are separately charged. Position queries do not directly provide next-head queries.
**Checks:** 31,284 exhaustive cases cover all cyclic orders on 2..5 nodes, weights 1..3 and every primary node. Independent rotation sorting verifies runs and SA; explicit head-position sorting verifies all (ell,N,h,j,SA) tuples against scalar psi. The published abcabcxabcabcy case gives (7,0,0,0,7), with true match six bytes. A 2*10^30+2-byte construction remains seven compressed runs and is never expanded. Python compilation and the deterministic checker pass.
**Next:** fixed-alphabet run-preserving encoding and a precise preprocessing/access-model lower bound remain mathematical questions. No production or workstation adoption follows. Distinct contraction, marked-position, true-match, selected-set and Open-strip investigations retain their ownership.
