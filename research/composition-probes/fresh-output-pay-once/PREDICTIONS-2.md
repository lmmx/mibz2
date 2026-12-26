# Second predictions for the memory-traffic run

Written 26 December 2026, 19:20 UTC. `bench-ten-worker-memory-traffic-i9` (#4104) started at 19:10:11 UTC and had
published only its `started.json`; nothing from it had been read. `PREDICTIONS.md` stays as it was frozen and is scored too.
These numbers come from a replay corrected before the run was known to have started: the file's real blocks in the file's own
order, its 198 short blocks included, one address table, and a third L3 policy (`waves/wave-2.json`, lens `audit`).

**R4 and R5 of the first file are void.** That run's 8-thread cell leaves all 20 CPUs allowed. `whole_output_workers`
(`src/parallel.rs`) wants at least as many threads as physical cores, so eight threads on ten cores take the streaming decoder,
not the route replayed here. The first file allowed for this and called R4 the one that matters; it will not be tested.

| `base`, x4, 10 threads | LRU | QLRU (documented for the family) | random victim | accept |
|---|--:|--:|--:|--:|
| S1 reads, GB | 1.28 | 1.14 | 1.52 | 1.05 to 1.65 |
| S2 writes, GB | 1.84 | 1.69 | 1.91 | 1.60 to 2.10 |
| S3 both, GB | 3.12 | 2.83 | 3.43 | 2.70 to 3.70 |

- Sum: refetched scratch lines a block (16,176 / 13,874 / 20,206) times 932 blocks and 64 bytes, plus 0.22 GB for the output
  (1.05 KiB a page, observed at 0.5.35) and two passes over the 47 MB input. Writes are the replay's written-back lines.
- **What a miss means.** Reads below 0.93 GB: there is less refetching than either replay says, and every price here that
  removes refetched scratch is withdrawn, stage pools included. Reads above 1.65 GB: traffic the replay does not see, and the
  prices are unsupported in size but not in direction.
- **What a hit does not mean.** The run counts lines. It does not price one. The records hold 3 to 32 cycles a line.
- S4, `A2` less `base`, reads: within 0.08 GB of zero, from the first trace only (11,294 against 11,239 lines, one order).
  Writes were not separated.
