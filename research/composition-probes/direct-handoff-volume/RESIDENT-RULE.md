# How much of the caller's released space was resident?

26 December 2026. After the [first held-out traces](retire/README.md)
and the first ×4 trace pair, before adding a residency observer. Follow
the same attempt from the scanner through the last scratch releases.
No new decoding intervention, eviction, worker affinity, page request
or hardware timing. Searches at `a60552acc` include `smaps`, `VmRSS`,
`minor faults`, `fault counts`, `scratch drop`, `drop(carry)` and
`first-touch`. The [November heap census](../../../docs/notebook/2026-11-28-opencells-rss-heap-census.md)
found a difference between capacity and live pages on a different
worker. The [older public call](LEDGER.md) reported 218,358 minor faults
on average. The address ranges of `munmap` reveal neither number.

## Test

Use private copies of the current control and T, both compiler layouts
as in [their trial](T-CHECKS.md). One new process per input and role,
public call with the same ten-worker topology fixture and independent
byte checks. Inputs are ×1, ×4, the held 256 and the full separate
Wikidata prefix. No wall or CPU time fields. Keep no raw addresses
or paths in the report. Use safe, read-only observers in test builds.
Measure the calling process's own maps, resident and dirty page counts
and minor and major fault counts. Include two successive entry samples
to reveal the observer's effect. Preserve activity in the samples.

Sample after initial destination reservation, after the epoch has
returned and chain validation passed, around the drop of the state
containing the free or pending carriers, after shrink and after API
return before opening the verification file. Check single-epoch
coverage, output address, lengths, capacities and exact output.
External thread cleanup can overlap. For a separate final control
also check what is released after the caller drops the verified Vec.
Keep it outside the call.

For a pre-snapshot mapping of length L, q resident bytes, with d
bytes of its address range absent at the next sample, bound resident
bytes on the disappeared range by

    max(0, q − (L − d)) ≤ disappeared resident ≤ min(q, d)

Sum over disjoint mappings. The same calculation applies to private
dirty bytes and to a selected destination subrange. Include only full
pages in a required lower bound on the caller's output. Include edge
pages in an upper bound. Distinguish disappeared addresses from a net
RSS change, reused addresses, or bytes unmapped during the interval.
Check the arithmetic against exhaustive small maps including holes
and split or coalesced VMAs. Maps are sequential reads, not an atomic
kernel snapshot. Do not attribute all disappeared memory to any one
allocator object.

## Forecast and decision

* On ×4 expect 962,315,200 bytes initially reserved. At most 1 MiB
  of that resident initially. Expect all whole pages of the returned
  output private dirty after the epoch. The release of the speculative
  tail at shrink should remove at least 120 MB of address space and
  at most 1 MiB resident. Expect no copy and no change of address.
* On ×4 between shrink and API return, expect 40–75 MB of address
  space and **at least 20 MB** of resident pages to disappear. On the
  held 256 expect a larger resident amount, at least 30 MB. At the
  preceding state drop expect less resident memory to disappear than
  in the final interval. Check the paired ordering per layout and role.
* In the absence of huge pages, predict 210,000–240,000 minor faults
  within the instrumented ×4 boundary and zero major faults. Predict
  a count above one minor fault per 4 KiB output page on each file.
  Predict the excess on ×4 over one per page is less than twice the
  excess on ×1. Do not interpret excess as exact non-output faults.
  Confirm whether anonymous huge pages are actually present and report
  any miss. Expect under 32 minor faults between the two entry reads.
* Require full coverage, source agreement and valid resident bounds.
  Any inconsistency stops that interpretation. Material resident drops
  would justify separating destruction of the scratch and destruction
  of the output in the ledger. The results cannot price an unmap on
  another machine or make a timing claim for T.
