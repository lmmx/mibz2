# Twelve moonshots: Claude's list (17 December 2026)

Written independently of the [Neon](../2026-12-17-neon-moonshots.md) and [Carbon](../2026-12-17-carbon-moonshots.md) lists, under the same brief: the same complete, exact output, dramatically faster, with no GPUs, profile-guided builds, output-format changes or Wikidata-only tricks. Baseline: v0.5.33, Wikidata x4 in about 145 ms (5.77 GB/s) on the i9-10900K.

"None found" means a keyword search of the repository found nothing, not that the idea was never tried.

## Two measurements behind the first two ideas

Both were taken on 214 real Wikidata blocks rebuilt from the `bench-data` windows, on the 2-vCPU VM.

- **Copies.** A simple greedy search (8-byte minimum match, at most 64 candidates per position) rebuilds each block of about 900,000 bytes from about 6,200 copies of earlier text plus 57,000 new bytes. Allowing copies from earlier blocks left the count unchanged at about 6,300. Today's output program uses about 114,000 codes per block: about 7,300 long phrases and 107,000 short pieces, mostly single letters.
- **Executing a supplied copy list.** One VM core rebuilt every block byte-exact at 16 GB/s (0.062 ns/B). This leaves out finding the list, checksums and fresh output memory, and required copy sources at least 32 bytes back.
- **Random IDs.** Statement GUIDs are 3.9% of the text but at least 28.6% of the compressed data: about 960 per block, nearly all unique.

## The twelve

| # | Moonshot | Past work | What would kill it |
| --- | --- | --- | --- |
| 1 | **Rebuild blocks from a short copy list.** Derive about 6,200 copies per block from the compressed structure, then execute them. | 18 November notes found a similar ideal list (11,145 copies for one block, stricter model). Known algorithms locate copies one at a time and cost more than inversion. | Proof that locating the copies needs about as much work as today's construction. The budget for 10 GB/s is roughly 33 ns per copy. |
| 2 | **Decode random IDs together.** All IDs in a block start from the same surrounding text, so advance hundreds in step instead of one by one, using run structure seen at run time. | 6 December notes put GUIDs at 28.3% of non-repeat visits. Attempts to predict them failed, as they are truly random. | The batch costing as much per character as today's walk. |
| 3 | **Positions first, text last.** Work out where everything goes using numbers only, then write all text in memory order. | A November numbers-only version took as many steps as the normal one. | No way to use fewer steps. |
| 4 | **Two decoders in one block.** Send repetitive and random parts to different methods, then join them. | A hybrid was tried on 2 December. | Splitting and joining cost more than they save. |
| 5 | **Several letters per step.** Needs a new algorithm, not tuning. | A November survey found no published method. | A proof that one step per letter is unavoidable on real blocks. |
| 6 | **Eight construction steps at once.** Group steps and solve each group in one vector or table operation, removing unpredictable branches. | Grouping was checked on paper on 8 December. | Groups too short or irregular to batch. |
| 7 | **Never leave the core.** Fit everything about a block into one core's 256 KB cache; a copy list plus new bytes is about 110 KB. | Smaller layouts and a cache-sized walk were tried on the old structure. | The list cannot be built without larger scratch memory. |
| 8 | **Optimistic decoder.** Assume every block is ordinary, drop rare-case handling from the fast path, and redo a block safely when a check fails. Memory safety stays. | None found. | Rare cases turn out to cost almost nothing today. |
| 9 | **Read runs, not symbols.** About 2 ns per run against roughly 6 today. Reading is 21% of the time. | The most heavily explored area, with many stopped attempts. | The same one-symbol-at-a-time dependency that stopped earlier versions. |
| 10 | **Random zones as 4-bit data.** Random hex is at least 35% of the compressed data; detect such zones at run time and read many 4-bit values at once. | A 5 December note suggested spotting hex-heavy blocks. No build found. | Hex symbols too mixed with ordinary text to batch. |
| 11 | **Free output memory.** The ten idle hardware threads prepare every page ahead of the writers. | A helper thread gave 18% on the old route at ten threads on the i9, stopped for 2.9% more CPU against a 2% limit. | Shared cores slow the busy threads by as much as they save. |
| 12 | **Evolve the decoder.** Agents change one stage thousands of times, keep only byte-exact and faster versions, and breed from the winners. | Suggested on 2 December for small pieces. No run found. | Winners vanish on held-out data or aligned builds. |

## Ruled out while drafting

- **Learning across blocks** as a breakthrough: measured above; copies per block did not fall.
- **One block on many cores**: built in October; a later estimate put the gain under 1% when there are many blocks.
- **Decoding at once and learning as you go**: four byte-exact attempts on 13 December; even with part of the set-up supplied free, the best only tied an earlier production kernel.
