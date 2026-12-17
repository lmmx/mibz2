# Moonshots from three independent lists: assessment and ranking (17 December 2026)

Three lists of twelve moonshots were written separately under the same brief: the same complete, exact output, dramatically faster, with no GPUs, profile-guided builds, output-format changes or Wikidata-only tricks.

- [Neon's list](../2026-12-17-neon-moonshots.md)
- [Carbon's list](../2026-12-17-carbon-moonshots.md)
- [Claude's list](claude-moonshots.md)

This page reads each idea at its strongest, then combines all 36 into one ranking for prioritisation. Nothing here has been run on the i9.

**How "best case" is estimated.** It is the gain for the whole decoder on Wikidata x4, assuming the list's claimed stage speed-up holds in full, using where v0.5.33 spends its CPU time in the 17 December ledgers (VM): Huffman 12%, move-to-front 9%, construction first pass 10%, induction 17%, wiring 5%, tour 8%, spelling 17%, page faults 16%, CRC 2.5%, block scan 2.5%. Many ideas target the same stage, so the figures do not add up.

## Neon

| # | Idea | Closest past attempt | What's new | Best case |
|---|---|---|---|---|
| 1 | Read 8–16 blocks at once, entirely in vector registers | Several blocks at once: 1.2–1.7× slower, due to table lookups | No lookup tables. Its rough draft ran at 1.3 ns per symbol, against ~2.0 now | ~10% |
| 2 | Two blocks' move-to-front in one vector instruction | A joint version: 4–11% slower, as its table overflowed the cache | A table 8× smaller. Measured 0.6 ns per symbol, against ~1.5 now | ~7% |
| 3 | Build the structure backwards, removing the sort queues | 16–20% faster on dense data, but no gain on Wikidata | 0.5.33's output tape avoids the backward spelling that blocked it | ~12% |
| 4 | Absorb short runs that land wholly inside one long run | Simpler cut-offs blew up memory 8× | Picks runs by where they land. Measured 39% fewer rows, small enough for the core's cache | ~5–10%, and enables 10 |
| 5 | Construction that tracks positions only, building words later | An earlier version copied bytes at every step | No copying. Short words are deduplicated; the copies were measured at 6–90× bloat | ~12% |
| 6 | One-byte codes for the 255 most common pieces | None found | They cover 94% of Wikidata, halving the tape | ~8–10% |
| 7 | Write long words straight to memory with a precomputed checksum | Bypassing the cache was slower on ordinary pages | Drops the double copy and checksums each long word once | ~15% |
| 8 | 2 MB pages, zeroed early by idle threads, then bypassing the cache | Huge pages alone gave no gain; a helper thread gave 18% at a CPU cost | The combination. Measured 2.2–3× faster on 839 MB on the VM | ~18–25% |
| 9 | Reuse output memory between decodes | Raised as an open question in the 17 December ledger | No kernel zeroing on reuse. Measured 21 GB/s | ~30%, repeat decodes only |
| 10 | Use all 20 threads, with small working sets | 20 workers were 22–29% slower in 0.5.1 | Ideas 3–5 shrink each worker's memory 6× | ~1.4× more, if 3–5 work |
| 11 | Give each core a batch of 8–16 blocks | Today it takes one block at a time | Keeps ideas 1–2 fed and each block on one core | ~5–8%, mainly enables 1–2 |
| 12 | One engine for code, prose and binaries | Random data −48%, text +6% slower | Combines 4 and 5 with a smaller table | ~0 on Wikidata; 2–3× on other files |

## Carbon

| # | Idea | Closest past attempt | What's new | Best case |
|---|---|---|---|---|
| 1 | 2 MB pages prepared ahead, written through registers bypassing the cache, checksum in registers | Bypassing the cache: 5% slower. Huge pages: no gain | The combination. Measured 854 → 328 ms on 840 MB on the VM, including releasing the memory | ~20–30% |
| 2 | Build backwards, filling output pages from the end | Same past attempt as Neon 3 | Wiring done with vector writes | ~12% |
| 3 | Weld runs that never split before construction | Doubling tables grew too big, 1.8–2.2× slower | Measured: 93% of runs never split, 64% map exactly one-to-one | ~10%, plus cache fit |
| 4 | On dense files, contract every run that doesn't split | A 16-bit table was 18% slower on text | 25× less memory per worker | ~0 on Wikidata; over 2× on prose, code and binaries |
| 5 | Construction without empty placeholder pieces, using simple pairs | A mixed version was 4–5% slower, from branch misses | No branches. Removes 58% of pieces, which carry no text | ~15% |
| 6 | Fuse chains of single letters with cache-sized sorting passes | Random-access doubling was too slow | Sequential passes. Measured: 74% of letters sit in streaks of 4 or more | ~10% |
| 7 | Prepare the output while waiting on memory | Two related attempts gained 0.3% and 1.2% | Uses idle time during cache misses. Measured: 81% of bytes are 100-byte pieces | ~14% |
| 8 | Walk four blocks at once straight into the output, with no tape | None found | Measured 6–16% faster, before welding | ~8% |
| 9 | A compressed table for random data, small enough for the shared cache | A 16-bit table still overflowed the cache | 1.3 MB per block, against 2.2 MB | ~0 on Wikidata; 3.5–10× on random data |
| 10 | Decode a whole run of zeros in a few register instructions | Same past attempt as Neon 2: 1.5–1.6× slower | Keeps the fast table and treats runs separately | ~5% on Wikidata; large on columnar data |
| 11 | Short codes looked up from registers, across 16 blocks | A two-block version overflowed the cache | Tables held in registers | ~10% |
| 12 | Find block boundaries 3,000× more precisely | A two-byte filter gained 4.5× | Checks a third byte | ~2.5% |

## Where the lists converge

| Target | Neon | Carbon | Claude |
|---|---|---|---|
| Write output once: 2 MB pages, bypassing the cache, checksum in registers | 7, 8, 9 | 1 | 11 |
| Merge whole runs so each block fits in one core's cache | 4, 12 | 3, 4 | 7 |
| Build the structure backwards, deleting the sort queues | 3 | 2 | – |
| Construction without empty placeholder pieces or word copying | 5 | 5 | – |
| Handle the ~100,000 tiny pieces per block in bulk | 6 | 6, 7 | 1, 2 |
| Read several blocks at once in vector registers | 1, 2 | 11 | 9 |

## Disagreements a short test can settle

1. **Multi-block vector Huffman.** Neon's 8-lane draft ran at 1.3 ns per symbol against about 2.0 today; Carbon's rejected 16-block version took 6.7, three times slower.
2. **Walking several blocks at once.** Carbon measured 6–16% faster; Neon's rejected version was 1.6–3.5× slower. Carbon's used merged, smaller structures.
3. **Huge pages on the i9.** The x4 core-ms ledger found no gain on the VM with ordinary writes, and an i9 run is registered (#3478). Carbon also measured a 6-second stall when memory was fragmented.

Some reported write-path gains include releasing memory after the call, which is outside the API's own time.

## Combined ranking for prioritisation

Ranked by best case and viability together. **Viability** weighs measured evidence, independent agreement, and how directly the closest past failure has been answered.

| Rank | Idea | From | Best case (Wikidata) | Viability | Why it ranks here |
|---|---|---|---|---|---|
| 1 | **Write output once**: 2 MB pages prepared ahead (by idle threads where possible), writes bypassing the cache, checksum in registers | Neon 7, 8; Carbon 1; Claude 11 | ~20–30% | High | All three lists found it separately; measured twice on the VM; explains why huge pages alone failed. Open: the i9's zeroing cost and fragmented memory |
| 2 | **Construction without placeholder pieces or word copying** | Neon 5; Carbon 5 | ~12–15% | Medium–high | Two lists independently; the waste is measured (58% of pieces carry no text). The past failure was branch misses, which both designs remove |
| 3 | **Reuse output memory between decodes** | Neon 9 | ~30%, repeat decodes only | High | Measured 21 GB/s; a caller-buffer prototype already exists in open work. Needs an owner decision on the public API |
| 4 | **Merge unsplit runs before construction**, so each block fits one core's cache | Neon 4; Carbon 3; Claude 7 | ~10%, and enables 8 and 13 | Medium | Two lists measured it (93% of runs never split; 39% fewer rows). The past failure was table size, which this avoids |
| 5 | **Build the structure backwards**, deleting the sort queues | Neon 3; Carbon 2 | ~12% | Medium | Two lists; the past attempt gained 16–20% on dense data, and 0.5.33 removed its blocker on Wikidata |
| 6 | **Rebuild blocks from a short copy list** | Claude 1 | Very large if found: spelling ~10× and much of construction gone | Low | Executing a supplied list measured 16 GB/s on one core. Finding the list cheaply is unsolved |
| 7 | **Handle tiny pieces in bulk**: one-byte codes, fused letter chains, output prepared during memory waits | Neon 6; Carbon 6, 7 | ~10–15% | Medium | Three mechanisms on one measured target (94% coverage; 74% of letters in streaks). Related past attempts gained only 0.3–1.2% |
| 8 | **Use all 20 threads with small working sets** | Neon 10 | ~1.4× more, if 2, 4 and 5 work | Low now | Large multiplier, but 20 workers were 22–29% slower in 0.5.1. Depends on earlier ranks |
| 9 | **Decode random IDs together** | Claude 2 | ~15–25% if it works | Low | IDs are 28% of slow steps; no mechanism tested yet |
| 10 | **Two blocks' move-to-front in one instruction** | Neon 2 | ~7% | Medium | Measured standalone at 0.6 ns per symbol against ~1.5 |
| 11 | **Read several blocks at once in vector registers** | Neon 1; Carbon 11; Claude 9 | ~10% | Low–medium | Three lists, but measurements conflict (1.3 against 6.7 ns per symbol) and past versions stopped |
| 12 | **Walk four blocks straight into the output** | Carbon 8 | ~8% | Low–medium | Measured 6–16% faster unmerged; Neon measured a similar design slower. Needs 4 first |
| 13 | **One engine for code, prose, binaries and random data** | Neon 12; Carbon 4, 9 | ~0 on Wikidata; 2–10× on other files | Medium | The biggest gains outside Wikidata; ranked here only because Wikidata is the yardstick |
| 14 | **Evolve the decoder** | Claude 12 | Unknown | Medium as a method | Cheap to run unattended; winners must survive held-out data and aligned builds |
| 15 | **Optimistic decoder** | Claude 8 | Unknown, perhaps 5–10% | Unknown | None found; cheap to measure how much rare-case handling costs |
| 16 | **Zero runs in a few register instructions** | Carbon 10 | ~5%; large on columnar data | Medium | Answers a measured past failure directly |
| 17 | **Give each core a batch of 8–16 blocks** | Neon 11 | ~5–8% | Medium | Mainly an enabler for 10 and 11 |
| 18 | **Random zones as 4-bit data** | Claude 10 | Unknown | Low | None found |
| 19 | **Eight construction steps at once** | Claude 6 | Unknown | Low | Paper analysis only |
| 20 | **Positions first, text last** | Claude 3 | Unknown | Low | A numbers-only version took as many steps |
| 21 | **Two decoders in one block** | Claude 4 | Unknown | Low | A hybrid was tried on 2 December |
| 22 | **Several letters per step** | Claude 5 | Very large if possible | Very low | No known algorithm |
| 23 | **Find block boundaries more precisely** | Carbon 12 | ~2.5% | High | Below the ambition bar: the stage is small |

### Suggested order

1. Ranks 1 and 3 together: the write path and memory reuse share a mechanism, and rank 3 needs only an API decision.
2. Ranks 2, 4 and 5 as one construction programme; each makes the others cheaper to test.
3. A one-hour test of the Huffman disagreement before anyone builds rank 11.
4. Rank 6 as the long shot.
