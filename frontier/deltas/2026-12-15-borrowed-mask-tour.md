claim: decoder-composition--borrowed-mask-tour
by: codex
outcome: done
evidence: [results](../../research/composition-probes/borrowed-mask-tour/README.md), [frozen sequence](../../research/composition-probes/borrowed-mask-tour/LOG.md), 6e8cda9f8f41f9ec89f989a4656c652166818fde, data tree 89ccc7c35aea45dbade08aaaa5e85f76c103acbc

On three VM CPUs, moving one of four pool slots from copying to decoding
cost 6.1% on the second half of Wikidata. With the same child allocator
hint in both arms, the move saved 18.5%. Interaction 0.733 [0.704, 0.903],
17/20. The hinted 3+1 layout tied 3+2 on wall with lower CPU and RSS.

Reusing the selector's first 512 KiB of probes in the bounded pool
returned the complete Vec in 0.747 times stock wall on the reserved six.
The matched Open comparison missed at 0.980. Separate images on all
twelve gave 0.682 vs stock and 0.890 vs Open. Earlier runs guard risk
remains. Native pinned staged tests passed 267 with 7 ignored. The
unrestricted CPU quota assertion fails on stock and staged builds.

The first dependency is [low-thread-open-unification](../claims/low-thread-open-unification.toml)
and #3402. Compare any incremental pool proposal with that worker choice
in a fresh low-count registration. Preserve #3474 and the independent
page-provisioning investigation. No production, safety, queue or i9 change.

incidents: none
