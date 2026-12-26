# Which pages of the speculative tail are actually backed?

26 December, a separate untimed observation. The first default
[residency](RESIDENT-RULE.md) control on ×4 had 220,740 minor faults
and no swap or transparent huge pages. The destination shrank in
place. Exactly 123,514,880 address bytes disappeared then, with no net
RSS change. The smaps-only occupancy interval for those pages was
[0, 123,514,880]. Adjacent live pages can explain the entire RSS.
The net change is suggestive but is weaker than measuring the pages.
Keep the original observation and its unresolved forecasts.

Searches through `a60552acc` included `pagemap`, `present bit`,
`page presence`, `nonresident pages`, `fresh faults`, `destination
tail`, `RssAnon` and `page residency`. The [older mapping study](../../../docs/journal/2026-11-09-run-fed-fallback-codegen.md)
used physical frame information for a different question. Here
read only the process's **own** present and swapped flags for its
current allocation using Linux `/proc/self/pagemap`. No physical frame
numbers, flags of physical pages, other processes or privileged
access. No read or write of the target's contents by the observer.
No page advice or changes to allocation policy.

## Test

Keep the [nine snapshot boundaries](resident/README.md) and add
one flags pass for the current allocation at the six boundaries
where it is live. Stage independently on both pinned roles and
layouts. Direct request 10, the same independent references and
x1, ×4, held 256 and distinct 3,532. The byte checker stays in
force. No instrumented schedule used as a performance estimate.
A mask is private to a single untimed process and covers a contiguous
virtual region. Never provide it to any decoder. No bit position or
block information goes into this test.

Compute page extents from the pointer within its 4 KiB page. Only
**after** decoding partition earlier snapshots into pages intersecting
the final output and pages lying wholly past it. The last page of
output is included even if only part is used. Treat residency of a
partial page as a whole page when comparing with the upper and lower
smaps ranges for this same observation. Validate the partition on
aligned and nonaligned examples, including no tail. Require exact
page counts, full sample coverage, the original pointer kept through
return, no growth and all bytes matching. Fail the interpretation
if flags contradict smaps, including the effect of swap. Surface
unsupported OS behavior directly.

Predict on each workload

1. At most 16 pages present immediately after reservation. No pages
   reported swapped at any boundary.
2. All pages intersecting the final payload present at epoch completion
   and after the drop of the carried state. All still present after
   shrink, at return and following verification.
3. At most four wholly surplus pages present per observation before
   shrink, zero as the point estimate on ×4. Predict zero additional
   present surplus pages from epoch completion to the state drop.
4. Epoch completion to shrink should preserve the count of present
   payload pages. The total shrink in mapped address space should
   agree with the difference in page extents to within one page on
   ×4. Any disagreement calls for an explanation. A resident page
   need not be private dirty and its presence does not time a fault.

The purpose is to decide whether shrinking the overestimate touches
a large resident set. No claim of instantaneous RSS, i9 residency,
latency, or a new placement or public API opportunity.
