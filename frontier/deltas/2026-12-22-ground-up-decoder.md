claim: none
by: claude-code
outcome: done
evidence: docs/journal/2026-12-22-ground-up-decoder.md, research/explorations/ground-up-decoder/ (reference reader, tiny-block references, censuses, ledger, results/), predictions frozen at 9b9a090d, rows in frontier/dead-ends.tsv

**What was asked:** reimagine the decoder from the problem (second round on this direction, after #3872): three new end-to-end designs, kill them against the whole cost, take any survivor to a reference and a census.
**What I found:** no design survives. A (destination-first run-space tour, no constructor) costs 1.77x at L1-hit hops and 3.52x at L2 what it deletes (n hops, not m). B (anchor lanes from an F bucket, lane order learned last) is exact, gives 286-3,086 lanes on 16 of 16 blocks and one anchor cycle, but its ceiling is the chase headroom, 7.3% of CPU, and anchors were never the limit. C (inverse + RLE1 + CRC in one step) is bounded at 3.0%. A per-primitive ledger (counts x measured 10-thread prices) rebuilds the decoder's CPU to 241.7 ms against 267 measured; 83.88 ms needs it 14.9% lower warm and the public fresh call 41.6% lower. Long-word visits (6.4% of visits, 81% of bytes) cost 24.1 ms, 10.0% of CPU, 14.1 ns each for a copy priced at 1.7 ns. Two of seven predictions missed (A at L1 was 1.77x, not 2x; fan-in 4+ was 0.5%, not 5%); both recorded.
**What changed:** the journal entry, `research/explorations/ground-up-decoder/`, three STOP rows in `frontier/dead-ends.tsv`. No `src/`, no queue, no release.
**What's next:** price the 12 ns of a LONG visit beyond the copy (mispredicts, tape lines, store splits) with a per-visit perf split on one i9 block; ask whether a strip can be represented without an arena node (33 ns per strip of fixed work); the 49 ms fresh-vs-warm gap stays the open `needs_louis` API question.
**Caveats:** 16-18 real blocks per census, not 233; ledger is a model within 9.5% of the stage counters; the distinct-block strip counts were not measured; no timing taken.
**Incidents:** none
**Utility:** 1 | a ledger that reproduces the decode from priced primitives, three closed designs, and the one unexplained large unit (LONG visits).
