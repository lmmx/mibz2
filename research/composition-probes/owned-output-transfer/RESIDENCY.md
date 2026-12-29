# The returned allocation still has to exist

[Raw snapshots](results/residency.txt), [reader](residency.rs).
In a new process on this VM the four-worker forced attempt returned
a completely owned Vec. Immediately after return, before reading the
independent reference or mutating the result, the probe used the live
array's address range to select the intersecting Linux smaps rows. It
read no result bytes to establish residency. The probe then compared
the full contents and EOF, mutated the Vec, and dropped it normally.
This is a separate diagnostic, one snapshot per cell, with no stopwatch.
Compilation and fixture work overlapped. The first invocation reached
the joint link before its library existed. Only that link and its four
missing calls were completed later. No sample was discarded.

|fixture|returned bytes|page-rounded private dirty bytes|4 KiB pages|
|---|---:|---:|---:|
|x4|838,800,784|838,803,456|204,786|
|d1200|853,199,974|853,200,896|208,301|
|trail|216,256,000|216,256,512|52,797|
|decoy|61,447,936|61,448,192|15,002|

For **every** arm including baseline, the overlapping mapping had no
other pages, no swap, no anonymous huge pages and its entire size was
private dirty. The counter reader brackets the decode separately. No
major faults. The reported lower and upper bounds both account for
any unrelated objects in a coalesced mapping. A rounded boundary page
can still contain allocator metadata. The snapshot measures the live
result, not the high-water footprint, order or number of faults, kernel
zeroing instructions, or memory-controller traffic.

On x4 the baseline snapshot saw 211,758 total minor faults. The two
numbers are on the same scale. **Do not subtract them as a count of
scratch faults.** A page can fault more than once, an allocator can
reuse mappings, and this kernel does not label each counted fault
with its origin. The 1,223-fault difference in the nine-pair held-out
medians is only 0.58% of total faults. The 135.59 MB drop in charged
handoff operations addresses a different cost.

The late miss on trail is different. Replacing a mapping *after*
writing 74,324,000 B exposes another 18,146 rounded base pages of
prefix plus the copy. Removing it saved 19,361 median total faults
on trail. That is a plausible scale match, without assigning every
fault to a specific write. The final allocation on trail stays the
same size either way. On decoy the much larger proposed initial
reservation also ends in the same resident result. This cannot rule
out overspending on the way there or under an eager allocator.

## When the guess cannot be reserved

[refusal.sh](refusal.sh) intercepts only the six lazy request sites
in a disposable copy of budget.rs. The test wrapper refuses specified
requests on the caller thread, forwarding successes to the original
allocator. No allocator source changes or unsafe test code. The result
of the combined candidate is [recorded here](results/refusal.txt).

* On events, alerts, trail and decoy, refuse the speculative size.
  Observe exactly the old initial request next, and require exact output.
  On trail, refuse the replacement during late growth too. Preserve
  the written prefix through the old fallible resize fallback.
* Limit the allowed reservation to the original estimate and check
  the first request directly. Deny both initial requests and check for
  complete refusal. Require failure for a hard bound one byte short
  of events, then require exact bytes at the true length.
* Start with one byte of output space, force growth to 19,268 B and
  then to 2,317,695 B after ticket 87. Refuse fresh replacements.
  All four worker counts produced the exact 125-member result.

These checks exercise recoverable errors. They give no guarantee against
a later out-of-memory abort after an apparently successful reservation.

A separate [malformed-input extension](results/active-malformed.txt)
corrupted the first stored CRC, the last combined CRC, and added an
extra plausible candidate to each of the four inputs. All 12 still
requested the new larger estimate. With and without denying the first
allocation, the attempt refused and the public recovery matched the
serial error down to block and bit.
