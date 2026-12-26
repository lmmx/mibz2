# The speculative tail loses addresses without losing backed pages

[Presence rule](PRESENCE-RULE.md) at `fc2995c4c` ·
[Full records](resident/presence.txt) · [How to run](resident/README.md).
A separate untimed Linux run for each file, role and layout. Both
control and T returned the independently verified bytes each time.

On ×4, at reservation **one** of the 234,941 pages of the
destination was present. At completion **204,786** were present,
exactly the pages intersecting the final payload. Dropping the
carried state left this unchanged. The following shrink removed
30,155 wholly surplus pages (123,514,880 address bytes), **zero**
of which had been present immediately before. No other mapped
range disappeared at that step.

| File | Pages touching output | Of which wholly inside | Wholly surplus | Present before shrink on surplus |
|---|---:|---:|---:|---:|
| ×1 | 51,197 | 51,195 | 7,539 | 0 |
| ×4 | 204,786 | 204,784 | 30,155 | 0 |
| Held 256 | 45,484 | 45,482 | 7,522 | 0 |
| Distinct 3,532 | 652,149 | 652,147 | 107,677 | 0 |

All four observations per file agree. All 16 reservations began
with one present page in the eventual payload. All 80 payload
samples from the end of the epoch through verification had full
coverage, with no swap in any of 96 samples. No surplus page was
present in any of the 48 pre-shrink samples. Every lost extent
exactly matched the surplus. The predictions held.

There is no resident suffix here for a more exact budget (paper
idea Y2) to save releasing. The virtual reservation can still
affect the allocator, address space and page tables. No claim
about transient page use between observations or time to shrink.

## Which pages were private dirty?

[Supplemental rule](DIRTY-RULE.md) at `ffec13e0e` ·
[Four boundaries in 16 calls](resident/dirty.txt).
This uses only the flags experiment, keeping the earlier
[smaps-only uncertainty](RESIDENT.md) intact.

The staged sources leave the entire tentative output untouched
by the decoder after the joined epoch and validation. At each of
work completion, state drop, shrink and return, the reference bytes
contain at least one nonzero byte on **every** whole output page at
the observed alignment. Each page was present. Each overlapping map
was private writable anonymous memory with resident size equal to
its private dirty size. No clean resident page could fit there.
Hence all 204,784 whole ×4 output pages, 838,795,264 bytes, were
already private dirty at the first mark. Neither partial edge page
is needed for that conclusion. All 64 tests of this statement and
its two prerequisites met the forecasts.

The qualification is stability through sequential observations
of an ordinary anonymous mapping. A shared zero page can appear
present without being counted in RSS. The nonzero byte check excludes
this for every whole payload page. The flags alone cannot establish
private dirty status. This result bounds the amount of dirtied
storage **at** the barrier. It does not identify which threads
faulted or establish one minor fault per page. No attribution of
time, bandwidth or i9 page residency comes from these checks.
