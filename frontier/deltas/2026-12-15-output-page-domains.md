claim: decoder-composition--output-page-domains
by: codex
outcome: done
evidence: [executable study](https://github.com/lmmx/mibz2/tree/f21715c53427e50547f535328f709e8aa2ce64e9/research/composition-probes/output-page-domains), [raw rows and mapping traces](https://github.com/lmmx/mibz2/tree/f21715c53427e50547f535328f709e8aa2ce64e9/research/composition-probes/output-page-domains/data)

Group verified output by aligned 2 MiB destination extents, stream
the interior cache lines and request huge pages only on the exclusive
spare capacity of a single fallible virtual reservation. Fresh Vec,
ordinary allocator, growth, final shrink, checks and consumer paid.
The custom arm took 0.7838 [0.7487,0.8205] of the ordinary bounded
four-worker two-copier pool through the sum, winning 38 of 40 shuffled
x4 pairs on a Xeon VM. API ratio 0.7798, CPU 0.8105, peak RSS 1.017.
Median minor faults fell from 212,408.5 to 12,247.5. Text x8 guard
1.0233 through sum, 1.0451 API. Bytes, fold, placement, store boundaries
and error checks passed.

The unmodified pool with GLIBC_TUNABLES=glibc.malloc.hugetlb=1 at exec
took 0.7798 [0.7399,0.8220] through the sum. Local-only vs that control
1.0051 [0.9661,1.0457]. With both hinted 0.9900 [0.9544,1.0270].
No incremental win over the strongest control. Earlier screens found
much smaller elapsed effects. Report system time, faults and page
policy in future whole-output comparisons.

A specific trap costs far more than the win. With ordinary growth,
interior advice split the mapping, all three mremap growth attempts
returned EFAULT, and consumption took 2.84x. An underestimate can
still trigger it. No port, queue, production safety approval or i9
claim. Any unsafe port requires B5. Keep the existing allocator-only
contrast for a separately authorised workstation comparison.

Incidents none. Reproduction from a nested directory needed git
archive rooted at the checkout and now builds both pinned controls.
