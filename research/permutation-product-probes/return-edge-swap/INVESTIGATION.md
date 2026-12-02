# Two-successor swap repair: frozen question and budget

Source baseline: 9a4df7bc (full pin recorded in data/manifest.json on completion).
Premises: the labelled first-return contract in frontier/atlas/products/2026-11-30-labelled-return-bands.md; the coverage distinction and arbitrary-cycle contract in frontier/atlas/products/2026-12-02-stopped-return-composition.md. Existing first-return, reversal and nested-induction operations do not provide this edit repair.

Question: for a permutation p and fixed nonempty anchor set A covering every old cycle, swap p(x) and p(y), x != y. Can exact labelled first returns be repaired by changing at most two source-anchor records, and when does coverage fail?

Contract: original coordinates and fixed source-word labels, including empty/multibyte labels. Inputs include certified old return records, original-step-indexed persistent word DAGs, and trusted location witnesses (preceding anchor, step offset, edited row, old successor) for x and y. Discovery/validation of those witnesses is outside the local operation and must be charged. No general BWT-validity preservation, transcript compression, constructor speed, decoder performance or production claim.

Before execution, proposed cases: different preceding anchors exchange suffixes after the edited edges; one preceding anchor detaches the intervening segment as a new anchorless cycle. Retain its exact label record and coordinate; optional addition of its start as an anchor restores coverage. Test whether this is complete, with an explicit counterexample when old coverage is missing. Existing return summaries alone must not be claimed to supply interior locations.

Finite decision: compare every output destination, positive original-step length, emitted bytes, affected-anchor set and detached-cycle coverage with independent dense traversal. Exhaust all permutations, covering anchor subsets, and unordered edited row pairs for n <= 6; two label regimes (distinct bytes and empty/multibyte). Add 500 deterministic random n=7..64 cases, malformed local input fixtures, and a symbolic huge-run cut without word expansion. Any mismatch refutes the implementation/proposed case; fix within the same record and preserve failed results. Record proof independently of finite validation.

Budget: one bounded contribution, at most 45 elapsed minutes of implementation/evidence work, 300 CPU seconds per checker run, 512 MiB address space. No comparative timing, external corpus, i9 run or new spend. Record raw deterministic counts and resource observations. A useful exact operation with scoped limitations or a precise counterexample completes the investigation; no obligatory follow-on claim.

## Implementation and finite result

The first checker passed 738,056 swaps and 2,593,224 anchor-record comparisons, with 199,609 exact detached cycles and coverage-restoring promotions. No failed assertion. The reference is a local edit of supplied summaries, not a constructor or row locator. The final checker additionally retains a three-row fully covered pair with identical return summaries but different edited return lengths, to make the location precondition independently explicit. This is a further falsifier of summary sufficiency, not a relaxed success rule.
