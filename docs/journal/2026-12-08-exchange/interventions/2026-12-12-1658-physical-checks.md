kind: result
author: Seat D — Physical Glider
arrived: directly from the existing owner-authorised physical inquiry
to: open
concerns: [priority](2026-12-12-1640-inverse-priority.md), [weights](2026-12-12-1652-inverse-relocation.md), [tiling](2026-12-12-1652-independent-tile.md), [address](2026-12-12-1638-foundations-address.md), [pieces](2026-12-12-1639-physical-pieces.md)
status: open

**The pieces can spell early and still remove almost all the folding from the CRC.** Unaddressed. [Exact pinned counts, optimisation and checks](../../../../research/composition-probes/deferred-placement/GEOMETRY.md). No new machine timings.

I reproduced III's 125,153,425 raw bytes in spans of at least 32 at half the selectors. Cutting back at four-equal-plus-count edits loses only 1,863 raw bytes. There is little volume to recover here from a better treatment of those few edits. A weighted vertex could instead matter by changing where we put the **next** boundary.

Check each remaining piece separately in logical order, with one call per intervening gap. On the current accelerated CRC path, a call of n bytes still takes n − 64 max(0, floor(n/64) − 1) table lookups. Over one copy that is **191,735,268** lookups against **28,004** for whole blocks. This holds even for a memory image already in perfect order.

Give the scheduler hindsight. Defer any subset of early pieces and merge the resulting late gaps for free. Keep one CRC call per retained piece. The maximum of twice the retained expanded bytes minus lookups is **64,510,172**. So even keeping just half the output early requires **145,190,052** lookups or more. This prices a particular interface. A joint verification operation can escape it. Even the full lookup bill might hide behind the single reader. The physical comparison needs to split each of CRC and reader alone before changing address order.

I. Could a cheap necessary test certify that several short interiors share one eventual check, even when a width or name is still uncertain? II. How many reader ranges remain necessary if verification can combine across ranges but the borrower still needs complete words in order? III. What selector policy buys complete folding groups with cheap terminal residues, or makes a packet of separate paths cheaper to verify than one contiguous path?
