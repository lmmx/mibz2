claim: explore
by: claude-code
outcome: done
evidence: origin/evidence f8b21e4 (recalibrate-0518/run-20261128T100510Z, SHA-256 51fb951b...97f2, verified); docs/notebook/2026-11-28-explore-text-walk-concurrency.md

**What was asked:** explore off the map. I took the open puzzle in the shipped-knee note: text's worker CPU triples from 3 to 10 workers while its wall stays flat, and that note put it down to lifecycle and waiting.
**What I found:** the cause is contention between concurrent Segmented fallback walks, not a per-worker cost. On the i9, the same 8 text workers given 10 instead of 8 physical cores (pinned, no SMT) spend 1.354x [1.253, 1.369] the CPU on the same blocks. Random gives 0.958 and Wikidata 1.007. A lifecycle cost depends on k, not on cores, so it cannot produce that.
- **Active walks (W/wall) explain all three corpora.** Text's W is flat to about 2.2 active walks, then rises to 2.3x at the shipped 8/32 plan and 3.3x at k = 10. Text's scanner (+60%) and reader inflate too.
- **Random** takes the same route but its slow scanner caps it at 2.3-2.8 active walks, so W stays flat.
- **Wikidata** runs 5-8 active OpenCells walks at about 1.5 MiB each and stays flat to 8 workers.
- **The footprint fits the onset.** The fallback route's per-worker heap on text is about 13.7 MiB (heap-census note), about 6 MiB of it hot, so three walks fill the 20 MiB L3. That is the `#1053` footprint law on the route 11/12 text blocks take.
- **Locally (4-vCPU VM, 260 MiB L3):** gdb puts the route at `room_segments` (`src/bwt.rs:1531`). Each worker's first walk grows its glibc arena one page at a time, about 540 `mprotect` calls a worker (a warm-up cost). Text's TLB-shootdown IPIs grow with k (28 -> 631 at k = 1..4) but do not come from those `mprotect`s (`MALLOC_ARENA_MAX=1` leaves them); their source is unidentified. There is no user-time inflation on the VM, as expected with its L3.
**What changed:** new notebook note; the surface Seg row's room_8w corrected (it said linear scaling off Wikidata); idea `fallback-walk-footprint` (P3: a PMU confirmation cell on the i9, then a footprint cut or a concurrent-walk cap).
**What's next:** the cheapest confirmation is one i9 PMU cell: text, k = 8, pinned 8 vs 10 cores, L3-miss stall cycles plus the user/sys split. The footprint cuts named in the claim are zero-unsafe: an exact `tt` reservation (also in the heap-census note), and segment buffers from one slab.
**Caveats:** one bundle, one machine. `thread_cpu` cannot separate L3 misses from DRAM bandwidth or kernel memory-management contention. The L3 attribution rests on the footprint arithmetic and the three-corpus pattern, not on counters. The -10..-13% text wall and -40% text CPU at 8/32 are derived, not measured.
**Incidents:** none
**Utility:** 2 | replaces a wrong attribution (lifecycle) of text's high-thread slowdown with a measured, route-specific one, and names the smallest confirming cell.
