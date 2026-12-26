# Two-order test contract

Frozen before code, following [Round 5](round5.md) prices
80e3b9687. Both variants start at the same Q3 control over
935239c7f. Preserve the original front, strip copy and image
order, BM8 body, narrow invariant, width certificate, tape limit,
code choices, metadata, retained link bits, lookup and tour.
No new unsafe code. No change to the one reserved i9 pin.

## Common invariant

In top order the original seal determines byte, logical width and
code. The previous Band end for the byte is the start of its
queue, independent of J1. At each chunk or epoch boundary split
the physical copy but leave the logical word, any suffix and
interior metadata untouched. Keep the first physical piece of
a terminal under the original id. Every additional piece takes
the next spare id beyond all original slots. Its unique incoming
edge comes from the previous piece. Each original final piece
continues at the original next bottom id. Hence replaying the
bottom chain starting with the first id of the original sentinel
partitions the destination rows 0..m, in increasing order. The
running sum is precisely the destination formerly assigned by
the whole bottom pass. There is no need for a Band vector.

Compute the traditional dictionary entries, raw mass and metadata
in the old order. Use temporary (id, within-node offset) names
for only the original suffix and interior items. Nonspiral
terminal widths are at most 32,768. A 16-bit id and a 16-bit
offset suffice. On consumption stamp the base rank into the
record just read and restore real destinations in a short
metadata pass. No new traversal of bands or rows. Preserve
the full check on dictionary and lane limits before any chase.

Copied ranges are initialized to the wider 32-rank boundary only
in dead destination space. The next piece starts at the **true**
end, and so overwrites every extraneous value before any live
read. Budget 31 initialized u32 destinations and 62 source bytes
past the corresponding end. The physical queue can use the first
62 bytes of the already initialized flat tape as read-only padding
**after** sealing, since the tape has at least 4096 bytes.
Do not depend on the last chunk being short. No early write to
the queue header used by Q3, no read through or beyond a spill.
Any ordinary safe index failure is a defect. Check active and
spare addresses, stale values, entry and exit of both guard zones.

Use only with m requiring ≥16 bits, at least 205 strips, Narrow
nonspiral, the direct 1008/1024 queues wholly resident in the
contiguous buffer and all descriptor bounds met. Keep old
routes otherwise. In both variants a 5s header fits the LONG
table. A warmed larger allocation after a qualifying block cannot
affect table presence for later tiny inputs. Even 32,769 words
less the entire old 17×204+12 demand leaves over 1024. For the
remaining large insertions the original header suffices by
itself. Plan and compare a sequence as well as cold calls.

## Tests and price decision

Test with the pinned compiler, layouts D/J. Compare the full
Wikidata 431 blocks and distinct 142, checking all old routes,
counts and bytes, allocation columns separately. A shadow image
may keep the old Bands for oracle checks. Validate dictionary,
logical entries, original successor and code on every rank, hit
emission and refusals, committed and rolled-back edit state.
Also run the synthetic rank, queue, seam and storage checks and
1,606 full fault responses, 10-thread ×1, ×4 and c06, library
and ×4 acceptance. Gate as in Round 5, even if allocation
exposure or a cost prediction is wrong. Training will report
bottom zero on full use, wire including metadata restoration,
seal including the new physical marks, and any setup outside
those regions in middle. Count guarded fallback if present.
No multiple comparisons of the same slice. Any instrumentation
correction must preserve the paid measurement, and be recorded.
