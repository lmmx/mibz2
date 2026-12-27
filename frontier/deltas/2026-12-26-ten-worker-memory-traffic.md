claim: decoder-composition--ten-worker-memory-traffic
by: antigravity
outcome: partial
evidence: research/composition-probes/ten-worker-memory-traffic/LEDGER.md, PREDICTIONS.md, data/power.md; PR #4104

# Ten workers zero 154 MB only to write it again: a separate page tape, registered for the i9

**The waste.** On Wikidata x4 with ten workers, `decode_parallel` zeroes 153.62 MB of page tape that it then overwrites. The tape shares its buffer with blocks that swap theirs away, so it keeps coming back short and is zeroed to length again. In a cache simulation with each worker's 2 MiB share of the L3, one worker's working set and one block of output no longer fit together.

**The change (A2).** The tape gets its own allocation, and a small block copies its rows out instead of handing over a block-sized buffer. Repeated zeroing falls to 19.96 MB and queued buffer capacity from 41.06 to 24.77 MB at ten workers. One worker runs 2.0% fewer instructions. It is safe Rust, the hot loops are identical, and eight files decode to the same bytes. None of this is a time.

**Twelve variants were tried.** Smaller queue chunks, reading the strips in place and keeping the cuts table each cost more instructions than they saved.

**The registration was replaced before any data.** The first one had 12 paired rounds and no pause between calls. From thirteen earlier pairs of arms on the i9, 12 rounds had a 24% chance to resolve the predicted 2.2%; 96 have 97%. Its scorer also let a missing x1 check or a missing counter percentage pass, never ran the x1 pairs it promised, and did not check huge pages. All of these now fail the run, with a test each. Its `base` was called 0.5.38 but is the master after it, so the tag is now measured too.

**What happened.** The head was reviewed, Louis authorised one attempt, and it ran on the i9: 0.44% slower on x4, STOP. The production change was closed unmerged. The result is in `2026-12-26-ten-worker-memory-traffic-readback.md`; this directory keeps the runner, the scorer and the frozen protocol it used.

incidents: none
