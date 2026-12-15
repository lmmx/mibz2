claim: scanner-edge
by: codex
outcome: done
evidence: [policies and validation](../../research/composition-probes/scanner-edge/README.md), [rule](../../research/composition-probes/scanner-edge/PLAN.md), #3142, #3143, #3144, d05799cdabbe76dd675bf5ad83ecab412894e569

End cc9e9a9817d6ba4f26a9e2b1df105acff6182a8b and Inner 97c58e60f937e3482dc850f24a7a1c2a7d9f3674 passed the separate checks. Both drafts closed unmerged and their exact branches retained. A second verification included post-close cleanup. Kernel placement and refused placement, damaged inputs, byte parity and early drop were checked locally. Retire the build and open scanner-edge-queue in its place with the identical stop test, separate ordinary queue ownership and fresh eligibility required.

Utility: 1 | A controlled test of whether an identical release can have different costs on adjacent CPUs. No workstation result yet.
