# Planning the width before spelling

The direct API in 0.5.31 has two jobs per block. Its first job normally
inverts the block into `Buffer.pre` and plans RLE1. After the output
prefix admits the block, a second job expands or copies it and returns a
CRC. The shipped bounded window, candidate scan, assembly order, size
limits, final chain validation and replay path are important. Keep them.

The observation is that a width, a checked tour and the output bytes
need not become available at the same time. The first job can give up
**both** the complete pre-output and ownership of the block's scratch.
The second job can consume a compact discrete object against the only
slice that will hold the result. [The script](handoff.py) inserts this
contract into the actual placement pool. [The Rust code](ticket.rs)
implements both cut points.

## The length equation and its condition

Let each retained row i carry a word Wᵢ and a link to the next row.
Use the interval probe's checked count positions. A hit points to a
count byte c following four copies of a letter a. The four copies stay
in place. Replace just that byte with c copies of a. For c = 0 the
operation is deletion, possibly of a whole word. No link changes.
On a complete orbit with original word mass n, the final width is

    L = n + Σ (c − 1)

over the hits. Permuting the edited words cannot change L. For one
row with several hits the constructor materializes only one edited
dictionary entry. The actual code accounts for the row once by
adding the edited length and subtracting the old length, with checked
arithmetic and #3497's bound. The dictionary can contain words longer
than 255. Their slots store offsets.

This uses #3497's interval discovery, exclusion, start-seam and overlap
guards at the pin in [PLAN.md](PLAN.md). It does not derive a new
detector. The stage splits off the prefix of its exact function up to
the tour call, retaining the raw mass, shape, code-space and edit
checks. The assumption still to discharge is **coverage**. In particular
a short marked cycle can represent repeated output. Even the correct
sum over all rows would be insufficient for such an orbit. Do not use
the equation unconditionally, or treat agreement with a CRC as a proof
of coverage.

## The executable object

A ticket owns a dictionary and one of the two forms below. Each form
uses the same interval metadata and 96-anchor absorbing-sentinel walk.
The anchor loop and cycle check are extracted from the pinned OSF source
by exact text boundaries. The writes in this version target typed u16
pages. No initialized byte buffer is reinterpreted as another type.

| Cut | Work before prefix admission | Object crossing the pool | Work with the final slice |
| --- | --- | --- | --- |
| Early | Scan, construction, discovery, edits and L | Edited u32 links, root, bit count and dictionary | Check orbit, write worker-local pages, spell and compute CRC |
| Late | Same plus orbit check and pages | Checked u16 page chains, order and dictionary | Spell and compute CRC |

Anchors begin with their saved outgoing edge and stop at the first
next anchor. A repeated nonanchor before hitting an anchor cannot
terminate and eventually exceeds m total steps. If two segments
intersect, their next anchor must coincide, which would prevent the
follower map being a single cycle through all anchors. Thus the
single-cycle check and exactly m consumed steps establish one complete
ordered orbit starting at the marked row. Refuse a bad root, a code
width colliding with the sentinel, impossible page geometry or a broken
walk. Each segment uses ceil(length / 256) pages. The total is bounded
by floor(m / 256) + 96, with two spare pages held by the code. Phase 2
reads each page in place. It converts no little-endian byte pages,
moves no unread codes into links and needs no collision boundary.

A successful plan rotates the three dictionary vectors by ownership
swap. Early rotates the link vector as well. On late the old links
are already dead. The ordinary constructor's n + 16 queue and flat
area stays with its worker across blocks. This still consumes space.
In particular the compact payload test below measures transmitted
logical mass, not all resident scratch. The pool is bounded by the
existing window of four times the workers plus concurrent finishes.
Optional boxed metadata avoids copying the arrays on every lock
handoff. A recycled buffer always starts with `ready = false`.

Spelling writes complete 16-byte inline slots in the interior, with
only the committed prefix contributing to CRC. A later slot may
overwrite padding but cannot alter any committed byte. The last few
bytes use exact copies, including empty words. LONG copies use checked
slices. CRC consumes committed 32 KiB tiles between pages and the final
suffix. The count must match L exactly. Tile boundaries impose no row
alignment condition.

## Failure semantics

An ineligible block or a planning decline uses ordinary inversion on
the original Runs. If anchors were overwritten during a declined late
plan, that graph is discarded and reconstructed. No caller may replay
a walk over edited links as a raw inversion. An early plan may already
have influenced later output offsets when its coverage fails. Every
slice is still bounded by the checked tail split. Failure of any worker,
capacity check, CRC or final chain check discards the *entire* result.
The shipped fallback performs the original decode to derive the exact
error or bytes. The new arms restore the stock public caller and disable
the precursor's alternate fallback walk. The only common testing
override for direct arms is the machine admission predicate in
`decode_parallel_direct`. No result bytes or previous members participate
in a new plan.

## Ceiling actually observed

[The unscored witness](logs/ceiling.txt) ran the fully checked interval
path on one canonical copy. It accepted 233 blocks with 209,697,662 raw
rows, 26,567,581 retained visits, 12,026 count edits and 209,691,304
output bytes. The remaining 8,892 bytes still require ordinary
delivery. The covered output share was 99.9958%. The sum of per-block
page allowances was 64,765,440 bytes. Used inline slots, width tags
and long spelling bytes added 15,125,994. Their combined mass was
38.10% of the corresponding pre-output. That passes the frozen coverage
and payload gates.

For ×4 these numbers imply up to 838,765,216 bytes of intermediate
output stores and the corresponding reads can disappear. This is
logical traffic. It gives no DRAM bandwidth or elapsed-time credit.
The typed page allowance plus dictionary is 319,565,736 bytes over
the stream. The early form instead transmits 425,081,296 logical link
bytes plus 60,503,976 dictionary bytes. Rotating the vectors does not
itself copy this payload, but moving its consumption between workers
may lose locality. These sums exclude vector overcapacity, metadata,
the still required construction arenas and ordinary refusals. They
also exclude the final contiguous allocation, its first touch and
CRC. All are present in the paid calls.
