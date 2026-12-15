claim: decoder-composition--whole-pool-parallel-copy
by: codex
outcome: partial
evidence: #3429, research/composition-probes/whole-pool-parallel-copy/README.md, implementation ce500eb327a04606b2acfa5d145e3aab217acb61, registration SHA-256 b39b82e601d0c0a12befba9279db4a7560c778157f5155fbfec4429ad0393102

The i9 whole-Vec gain is unknown. #3317 and #3340 remain BLOCK. A separate
composition can now test whether the current parallel copiers can deliver
the block pool's lending advantage while still returning the complete Vec.

The probe stages the 0.5.28 worker, chain and parallel assembly in an isolated
tree. The pool borrows the compressed slice and shares completed blocks with
the existing copiers. The unpinned i9 predicate, size and sampled block density
select the path. No new unsafe operations or default changes.

The first staged implementation at a7253013ed2f36f3e0bc9886c3a879f553d2b56e passed
five differential and boundary tests. On the VM with a machine override at 10T
it selected Wikidata, declined text, text ×8 and random, and matched every
output byte. The old size-only text loss remains a measured guard.
Before any physical data the final candidate also caps speculative parsing at
the scanner's MAX_ITEM before reading a candidate. The decision rule stands.

Next, independently review #3429 and verify the exact green pin. Integrate
the research archive and registration, acquire one verified completion row
for bench-whole-pool-parallel-copy-i9 and preserve release priority.
Score only verified final evidence. A gain calls for the production port
and ordinary acceptance gates. A miss requires a separate justified repair.
