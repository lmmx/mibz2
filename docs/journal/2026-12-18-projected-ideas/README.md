# Twenty-one ideas screened by projection before anyone built them

*18 December 2026. Investigation `explore--projected-ideas`. Research only: no decoder change.
The operative material (transforms, scripts, raw results) is in
[research/explorations/projected-ideas/](../../../research/explorations/projected-ideas/README.md).*

The [cache-distillate work](../2026-12-18-cache-distillate/README.md) gave mibz2 a recorded log of
every memory access Open's walk makes on each Wikidata block, and projectors that answer questions
of such a log: its footprint, where an i9-10900K's caches would serve each access, and how long the
memory system would take. This entry uses them as a screen. Twenty-one ideas, in three lanes, were
each written down as a change to the decoder's memory accesses and tested before anyone built
them. Where the change could be expressed as an edit to a recorded log, the edited log was
projected ("run"). Where it could not, the cheapest measurement that would kill the idea was made
("measured"). Three were argued from counted facts alone ("considered").

**Three survive, and none of them is a faster kernel.** Every idea that shortens the walk on its
own, including the best of them, two blocks walked in one thread at −22.6% of the walk's memory
time, buys at most about 6% of a decode, because the walk is about a quarter of it. Every idea
that changes the deliverable to skip work hits the CRC, the move-to-front pass or construction.
What survives is about where the output goes. If each block is consumed on the worker that
decoded it, with no fresh whole-output destination, the model's DRAM traffic per block at ten
workers falls from 3.4 bytes per output byte to 0.9. With construction's fill of the output
buffer also removed, it falls to 0.08.

## How the screen worked

The three lanes were set by the owner's brief:
- **(a)** full decoding toward 10 GB/s;
- **(b)** concurrency: how workers overlap, share the L3 and are scheduled;
- **(c)** a different deliverable: computing on the Program tape, searching the BWT string,
  decoding straight into a consumer.

The brief's constraints were: no GPU, no profile-guided builds, no costly stored index, and no idea
whose best case is a few percent.

**Recordings.** All 233 Open blocks of the pinned Wikidata file (SHA-256 `82f65ace…`) were
re-recorded at master `9a5bb2f5`, byte-exact against the decoder, as the cache-distillate entry
describes. For the whole worker (move-to-front, construction and walk), Valgrind's Lackey traced
the real binary on ten consecutive Open blocks (81–99) and five non-Open ones. The recorder's
marker stores split those traces into construction and walk.

**Transforms.** A new tool, `xform`, edits a log and writes a log, so every projector can read the
result. Its operations are generic: drop records, fold a region into a ring, move or rescale part
of a region, coalesce stores into whole lines, concatenate logs on one core, or interleave two
logs in one thread. It knows nothing of mibz2. Each walk variant was projected on all 233 blocks
(i9 model, warm, with the stream prefetcher), and each whole-worker variant on 1, 4, 7 and 10
cores sharing the model L3.

**One measured comparison was frozen first.** Counting a pattern by backward search on the BWT
string had its decision rule committed (`867547ce`) before it ran: keep it if counting costs at
most half of decoding the block.

## Corrections to what we knew

The brief listed facts to design around. The screen corrected two of them and priced a third:
- **Construction's stores are 38% of its accesses, not 61%.** Valgrind records string
  instructions (`rep stos`) as one store a byte. Of construction's 2.25 million recorded stores
  on block 85, 1.34 million are two such fills: one of the output buffer (about 879 KiB) and one
  of the links table (about 408 KiB). The hardware writes those a line at a time, about 20,000
  lines in all, which takes microseconds. "Fewer stores" is therefore a small lever. "Fewer lines
  touched" still matters, and b6 below uses it.
- **The output buffer is construction's scratch.** Construction fills all of it and then uses
  348–391 KiB of it for queues, before the walk writes the block's bytes over it. A worker
  touches 1,732 KiB, of which 801–847 KiB lies outside the output buffer.
- **The fixed cost per output byte is half settlement.** The latency test found about 65 µs a
  block on the VM beyond the per-row slope. Filtering for RLE1 runs and computing the CRC over
  each block's bytes, 8 KiB at a time and already in L1, takes 36.5 µs a block (0.075 ns a byte).
  The CRC alone takes 23.6 µs. The rest is spelling's per-word work. Fusing the passes moves
  that compute without removing it.

## The table

"Walk" percentages are the walk's projected memory time, summed over the 233 blocks, against the
unchanged walk. The projectors' resolution is 8.5%, and nothing closer than that is ranked.

| Idea | Lane | Closest past attempt | What's new | Memory change | Screen | Projected effect | Confidence | Verdict |
|---|---|---|---|---|---|---|---|---|
| a1 RLE1 and CRC settled inside spelling | a | single-pass RLE1+CRC; forward fusion; deferred-tour writer | priced | settlement's 28k L1 rereads a block vanish | run, measured | walk −1.4%; the 36.5 µs of compute stays | high | kill |
| a2 spell straight from the chase: no code tape, no evacuation | a | forward emission (not adopted); cycle-order gather | the tape's cost isolated | tape (~200 KiB) and evacuation vanish | run | bound −20%, but it comes from the code-to-slot chain, not misses; a tape kept in a 32 KiB ring −10% (≈3% of a decode) | medium | kill |
| a3 tape pages prefetched a page ahead | a | chase prefetch attempts | spelling's reads, not the chase | same lines, misses off the critical path | run | walk −5.2% | medium | kill |
| a4 one-byte tape codes | a | Neon 6 (untested) | first screen | tape halves | run | walk −3.2% | medium | kill |
| a5 three-byte links, no row cut | a | idea 4 (#3654) | every block | links 4 → 3 B a row, still over L2 | run | walk −6.2% (L3 loads −25%) | medium | kill |
| a6 two blocks walked in one thread | a | Carbon 8, moonshot 12; wider lanes | two blocks, not more lanes | footprint ×2 a core, 16 chains | run, 116 pairs | walk −22.6% (0.73–0.86); ≈5–6% of a decode; spills unmodelled | medium | kill (a few %) |
| a7 write-combined spelling | a | inline spelling variants | store count only | 125k stores → ~14k, same lines | run | 0.0% | high | kill |
| a8 construction without its two fills | a | uninitialised output (#3501, 1.006) | fills counted apart | 1.34M recorded stores vanish | measured | a few µs in hardware | high | kill (see b6) |
| a9 links laid out in tour order, no chase | a | labelled doubling; pair walk; fused cut | – | chase replaced by list ranking | considered | a doubling round costs about a visit a row | medium | kill |
| b1 walk-phase admission (≤ k walking) | b | staggered-phase pool; footprint admission | gates only the L3-heavy phase | same footprint, lower peak L3 demand | run | walk 14.7 L3 accesses per 1k instructions, construction 2.1 | low | **keep (provisional)** |
| b2 overlap-aware dispatch | b | step-5 cliff; pooled division | – | which blocks overlap | measured | in-order dispatch already gives 3.8 Open of 7 (over 5 in 2.4% of windows), 5.4 of 10 (over 5 in 32%) | medium | kill at 7; provisional at 10 |
| b3 phase-specialised cores | b | pooled division; cooperative decoder | – | ~480 KiB handed core to core via L3 | considered | the walk already reads links from L3 (232/233 blocks), so neither cost nor gain | low | kill |
| b4 scanner on a walker's sibling hyperthread | b | 0.5.1 at 20 threads (+29%) | complementary siblings | shared L1d/L2 | considered | L1d oversubscribed; no SMT model | low | kill (provisional) |
| b5 twenty workers | b | Neon 10 | – | 20 working sets | measured | 20 × 1,732 KiB = 35 MB (25 MB with b6) > 20 MiB | high | kill |
| b6 fill-free construction under consumer delivery | b | a8; #3501 | lines touched, not stores | worker 1,732 → 1,260 KiB | run, 1/7/10 cores | at 10 workers 12.5k → 1.1k DRAM lines a block | medium | **keep** |
| c1 decoding into a consumer on the worker | c | reuse output memory (#3653); write output once (killed) | no destination ever exists | fresh output's traffic and faults vanish | run, 1/4/7/10 cores | at 10 workers 47.2k → 12.5k DRAM lines a block (3.36 → 0.89 B per output byte); faults (16% of CPU) gone | medium-high | **keep** |
| c2 the Program tape as the deliverable | c | Program capture (0.5.33) | measured | spelling, settlement and output vanish | measured, run | 0.127 entries a byte, 1,582-word dictionary, walk −41%; CRC on the tape 1.87 ns/B vs 0.075 | high | kill (unless CRC is waived) |
| c3 grep by a per-word automaton on the tape | c | RLE1/CRC summaries | – | 0.127 transitions a byte | measured | still pays construction, the chase and c2's CRC | medium | kill |
| c4 counting by backward search on the BWT | c | copy list from BWT | count without construction | construction, walk, spelling vanish | measured, frozen | 0.863 × decode (MTF 0.38, ranks 0.49); exact | high | kill |
| c5 extracting matching lines by LF steps | c | – | – | – | measured | lines average 13.4 KB; needs a full-alphabet rank | medium | kill |
| c6 histograms and line counts from MTF counts | c | RLE1 run census | – | – | measured | MTF alone 0.38 × decode; newline wrong in 37/431 blocks; CRC unverified | high | kill |

Each row's numbers and sources are in
[findings.tsv](../../../research/explorations/projected-ideas/findings.tsv).

## What the kills say

**The walk cannot be shortened by much on its own.** Twelve walk variants were projected. The
largest feasible saving is −22.6%, from interleaving two blocks in one thread (a6). The walk is
about a quarter of a decode's CPU (tour 8% and spelling 17% in the 17 December ledger), so
that is about 5–6% of a decode before register spills. The code tape that spelling reads
back seemed at first to cost a fifth of the walk. Decomposing it showed something else: the
tape reads cost little as misses (−5% if they always hit L1), but they head the dependent chain
from code to slot. A design that removed them would replace them with the chase's own load, which
is slower.

**Different deliverables meet the same three walls.**
- **The CRC.** A Program-tape deliverable skips spelling, settlement and the output. It would
  need 0.127 tape entries per output byte at the 14.7 ns a CRC combine was measured to take
  (dead-end 120). That is 1.87 ns a byte, 25 times the measured settlement.
- **Move-to-front.** Backward search needs no construction or walk, but move-to-front alone is
  0.38 of decoding a block, and rank vectors for a pattern's bytes add 0.49. The total, 0.863,
  failed the frozen bar of 0.5. Its counts were exact: the 111 extra newlines it found are
  exactly the RLE1 count bytes equal to `0x0A`.
- **Construction.** Grep over the tape still pays construction and the chase, which are most of
  a decode.

## The three survivors, and the i9 experiment for each

**1. Decoding into a consumer on the worker (c1).** The output is never assembled into a fresh
whole-output buffer. Each block is consumed, for example hashed, counted or parsed, on the
worker that decoded it, from a buffer that worker reuses. In the model at ten workers, a fresh
destination costs 47,200 DRAM lines a block: the reads for ownership, the write-backs, and the
spill it forces on the other workers. A reused buffer costs 12,500. The page faults of a fresh
destination are also gone, which the 17 December ledger put at 16% of CPU. This is the
reuse-output result (cleared on the VM, awaiting an API decision in #3653) carried to its end.
The figure is an upper bound on traffic, because Linux zeroes a fresh page before the first
write, so the real fresh cost is the fault plus one write-back.

*i9 experiment.* Run a counter pass at 7 and 10 workers on Wikidata ×4. Compare
`decode_parallel` into a fresh vector with the streaming reader handing each block to a
consumer on its worker (for example, counting newlines and computing a hash in place). Count
memory-controller bytes and LLC misses per output byte, page faults, and CPU per block. The
projector's frozen figures are 3.36 and 0.89 bytes of DRAM traffic per output byte at 10
workers, and 1.86 and 0.07 at 7. Keep the idea if the measured ratio falls to half or less, with
CPU per block also down.

**2. Fill-free construction under consumer delivery (b6).** Construction fills the whole output
buffer, then uses about 370 KiB of it as queues. If the buffer were no longer the destination
(c1), the fill could go, and the walk's output could live in a ring of 256 KiB. A worker's
footprint would then fall from 1,732 to 1,260 KiB. At ten workers the model's DRAM traffic falls
from 12,500 lines a block to 1,100, and about fifteen workers' footprints fit the L3. Removing
the fill alone was null on the whole-output API (#3501), so the gain depends on c1.

*i9 experiment.* On top of c1's consumer route, compare the shipped fill with no fill
(construction's queues only) at 10 workers. Count LLC misses per block and CPU per block. The
frozen figures are 12,500 and 1,100 DRAM lines a block. Keep the idea only if LLC misses fall by
half and CPU does not rise.

**3. Walk-phase admission (b1), provisional.** Per instruction, the walk makes seven times as
many L3 accesses as construction: 14.7 against 2.1 per thousand. The i9 has already shown that
an L3 access costs more as cores are added (`bench-text-walk-l3`: task-clock +34% from 8 to 10
cores, with LLC misses unchanged). If that cost rises with concurrent L3 demand rather than with
active cores alone, allowing at most *k* workers to walk at once lowers the cost of every walk.
The other workers construct meanwhile. This differs from the staggered-phase pool (dead-end
145), which gated the whole decode after Huffman and removed no work. The case rests on L3
latency under load, which the projectors do not yet model. It stays provisional and unranked.

*i9 experiment.* First, measure the missing input: L3 load-to-use latency with 1–10 cores
running pointer chases, extending `distillate probe` from latency against size to latency
against active cores. Only if latency rises with concurrent demand, run the pool with walks gated
to *k* = 3, 4 and 5 of 10 workers. Count walk time per block and `CYCLE_ACTIVITY.STALLS_L2_MISS`.

## Limits of this screen

- **Valgrind's byte-split fills.** The correction above comes from them. Any projection of a
  Lackey log charges a split fill as a million stores, so fills were counted apart rather than
  projected.
- **Dropping a load also cuts its dependence chain** in the latency projector, which retires
  loads in order. Upper bounds from dropped loads (a2) were therefore checked against variants
  that keep the load.
- **Projector cores share no lines**, so hand-offs between cores (b3) could not be run.
- **Unchanged from the cache-distillate entry:** constant L3 latency, true LRU (spill is an
  upper bound), and the 8.5% resolution. b1, b2 at ten workers and b4 rest on L3 contention, so
  they are marked provisional until the i9's latency-against-cores curve exists.
