# Copiers own complete output page ranges

The prior whole-output screen (d161dbf1e24a14a40f46b3f10a1ba6832af7ba37,
research/composition-probes/strip-stream-split/evidence/profile.txt)
found 731 to 2708 ms summed copy time for the compact pool. The previous
helper STOP, worker THP STOP and output-write-allocate STOP remain.
Test a different mechanism. Can the existing copiers claim aligned groups
of final output pages, pay writable population in bulk and avoid competing
for their first store? No new fault thread or change to decoder scratch.
Also test the two independent effects of page policy and copy strategy.

Exploratory Linux x86-64 VM, Rust 1.99.1 opt=3 native codegen-units=1.
Source c5caa69d0e7229d91849cbc6716d49aa4dce5e3a with the identical src
tree to 6fc36e598d4880237ea034b8c90ccd219718fa9b. Reuse the exact
c4c9d7e69441f0af8e40f92f492a43cf1074b561 dec15 harness, production
whole::assemble plus the bounded whole-block parallel copy pool at
da0a91b179c4d715858dc05971758da6fc539fc4. Four workers plus two copiers
and a chain reader in both arms, no affinity, one active child. Input
resident, pinned Wikidata x4, discovery, CRC, placement, allocation,
reallocation, joins and final shrink paid. Compare API and API through
ordered full sum. Validate every output byte against bzip2 before timing,
length and fold every time. Check refusal and error propagation separately.
Stop for any changed semantics or unsafe access. Report system and user
ticks, faults, AnonHugePages and separate peak RSS. No PMU inference.

At most 24 formulations before 20:15 UTC today, 6–12 shuffled rounds
each for screening plus diagnostics. Look for lower geometric time ratios
and the costs of misses. Include glibc.malloc.hugetlb=1 (+h) explicitly
as a matched diagnostic on both sides. Do not credit a decoder change for
a global tunable. Use the strongest matched control and the public entry
for confirmation if promising. New 40 paired rounds per finalist on the
primary with two-sided 95% paired t intervals for log ratios. A transfer
candidate needs consumed geometric ratio <=0.95 with upper <1, API <1,
no more than 5% process CPU or peak RSS growth, no text x8 point loss
above 3% in a 12-round screen, and correct guards. No unchanged retry.
Public performance, a paid research result and workstation authority are
distinct. No queue, default edit, production safety claim or spending.
