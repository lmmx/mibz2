claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-output-reuse-i9-design.md; output-reuse/run-20261222T210833Z; bench-output-reuse-i9 at 67c0573e918e6b98808284652fa7c007f0f2f3f9
verdict: MATERIAL WITH GUARDS

# Keeping the output buffer makes repeat calls 8-11% faster on the i9, and more once frees are charged

- **Result (registered rule, one run):** kept buffer MATERIAL WITH GUARDS; growing sequence HOLDS. Later calls are 0.894 [0.892, 0.896] on Wikidata x4 and 0.923 [0.918, 0.928] on 1,200 distinct blocks. First calls do not change (0.999, 1.000).
- **Caller's frees charged:** 0.729 and 0.815. Six files of different sizes, each decoded once: 0.825-0.840 in all three orders, with no resolved cost for growth.
- **The buffer alone gives 67% and 75%** of what keeping buffer, scratch and threads together saves. Scratch alone 0.956 / 0.968; threads alone 0.996 / 0.989.
- **Guards:** 7.9 MB text is 1.109 [1.089, 1.128] on later calls; peak RSS is 1.022 on text-x8 and 1.051 on random. The process holds 866 MiB between x4 calls instead of 69.

Next: the owner's decision on an API. Before any production change: B5 on the mapping code, a hard physical-memory limit test, a non-`mremap` fallback, and an answer for text-sized outputs.

incidents: none
