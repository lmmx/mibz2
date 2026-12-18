# The placement queue owns the unfinished tour

At 0.5.31 a planner produces a block in Buffer.pre, scans it for RLE1,
then publishes a length. After every preceding candidate has a length,
a worker takes the corresponding disjoint slice of the final Vec. The
second task must still read the block, apply the plan or copy literals,
and check the CRC. OSF already spells that block once before the scan.
Its command pages share the output buffer, so the spelling pass needs
a rule for evacuating unread codes into dead edges when the two meet.

This probe changes what a completed planning task means. It can be a
dictionary, an ordered list of segment heads and tails, and the pages
the tour just produced. It contains the exact **edited** destination
length. This representation is executable by any worker. It needs no
access to the decoder that constructed it. The final slice comes from
the existing prefix calculation, exactly as in the shipped route.

## Why the length can be published

1. Construct the same retained rows, using the shipped admission tests.
   Use #3481's pre-tour calculation on the paid path. During construction,
   word flags identify quartets entirely inside commands. Suffix flags
   describe how many identical trailing letters can cross the next
   boundary. In the ordered retained rows, the first-letter interval
   and its repeated-letter refinements give the relevant prefixes of
   the opposite side. A hit names the row and the offset of the count.
   The row's word is the unit of change, even when many rows originally
   use the same dictionary entry. See the inherited proof and finite
   check in the parent directory.
2. A substitution keeps the four copies already in the original spelling,
   replacing just the count byte by that many further copies. A zero
   count can therefore make a command empty. The row gets its own new
   code referring to a sealed edited word. All other uses of its old
   code remain unchanged. Carry forward the signed length changes.
   Ambiguous overlaps, count-as-letter or a quartet beginning at the
   count, cyclic hits in the first four positions, invalid metadata or
   mass disagreement all refuse. The extension also refuses at 4,096
   hits, on code exhaustion or above twice the original length.
3. The raw mass check is essential. Covering all retained rows need
   not cover all raw bytes when a thick-only cycle is disconnected.
   Require raw mass equal to n and an ordinary OSF Phase 1 whose
   segment successors form one cycle covering exactly m retained rows,
   beginning with the primary anchor. The tour thus uses each row's
   length change exactly once. Nothing is published until both tests
   have succeeded. A failed tour can have marked links and an edited
   dictionary. Its recovery reconstructs from the untouched run records.
4. The planner returns the same level, end bit and stored block CRC,
   plus this exact length. The chain still guards the speculative result.
   A worker taking a finish task has the original pool's exclusive
   slice for the block. Only an exact final byte count and matching
   block CRC complete the task. Only a successful global chain and
   combined CRC check allow the public API to return this allocation.
   A failed attempt discards the entire speculative destination and
   invokes the unchanged shaped decoder, preserving its error metadata.

## What survives a task boundary

Each of the 96 anchors gets its ordinary chain of 256-code pages.
Besides the existing links, retain one six-byte tuple per segment in
final order, giving the head, tail and valid code count in that tail.
Move the sealed inline slots, widths and long-word pool into the job by
swapping the three Vec headers. A reused buffer returns its previous
vectors to that decoder. No pointer into another worker's scratch is
retained. Individual command destinations never enter the queue.

Construction keeps its n + 16 work area on the decoder in Scratch.rle.
Only the page bytes need an independent backing array across the
handoff. Use the Buffer.pre allocation as this array. Reserve up to
`(floor(m / 256) + 96 + 2) * 512` bytes for a fresh tape, checked
against n. Existing larger allocations can be reused, including ones
received by swapping with the nominally block-sized column buffer.
Both phases index pages backwards from the same logical end. This
identity holds for previously grown buffers, regardless of how much of
the unused prefix remains. A focused test changes that end to 100,019
and verifies a complete cyclic tour and CRC from three different roots.

The original pool permits at most four worker widths of speculative
jobs and one further width completing. A released buffer goes back to
the free list. No extra thread, unbounded output list, or new slice
allocation is needed. The absolute number of retained dictionaries can
increase. The measured ledger charges them even when the job is free.
A temporary run through a different schedule can retain different
capacities. See LIFETIMES.md for the earlier storage design.

## Final writer

The first 256 dictionary codes are literal bytes. In a group of 16,
copy the low bytes for the span preceding the next nonliteral, commit
only that span, then store the referenced word. A short slot store can
touch up to 16 bytes and advances by its actual length. Each store
stays inside the assigned slice. A group begins with room for 16 full
slots. Each consumed literal or short code uses at most one slot.
After every LONG copy check the remaining bound again. If it no longer
holds, continue with exact copies. No subsequent write can touch a
committed prefix. This also makes CRC updates at page boundaries safe.

Q spells and advances CRC on the assigned slice, flushing after a page
reaches 32 KiB since the last update. T uses a 64 KiB stack tile per
active writer and the same 32 KiB threshold. For a page exceeding the
remaining tile room, only the previously committed tile prefix is
copied and checksummed. Re-spell that page directly in the destination,
then continue with an empty tile. An artificially long 70,000-byte
word exercises this case under both scalar and detected kernels.

The comparison E buys the same interval edits but uses #3481's eager
in-buffer spelling, evacuation, and tile CRC. Assignment copies that
already edited result. Comparing Q or T with E therefore tests the
deferred representation as a whole, including different writer code
and storage lifetimes. B uses #3567's improved spelling independently
of the edits. S retains the original 0.5.31 decoder.

All extensions are isolated source transformations under this probe.
They use safe Rust. The production source tree, release defaults,
qualification branches and workstation queue are unchanged.
