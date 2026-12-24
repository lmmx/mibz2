# feed-feed-scratch-residency: per-worker scratch footprint and residency (inventor, climb C)

Feed item: `synth/FEED/scratch-residency.md` (principal, 2026-12-24). Root RawRuns->Output, prior memory-locality.
Status: **complete**. Two candidates: CD1 `claim-dead-wx` (CANDIDATE) and CD2 `claim-dead-all` (MARGINAL, the
traffic form, kept for composition). The other directions of the item are covered by prior records, shown in s1.4.
Evidence classes are kept separate: PROVED, PRICED and UNKNOWN. Nothing here is timed. Build-free: Python 3 and
numpy on the shared captures and the recorded counts.

Pins: decoder `10ffe9de12b6` (`/home/user/scratch/pic/base/src`); #3940 head `3e28f5db` (read with `git show`);
#3936 head `86c7749e` (read through the REST contents API, with no fetch and no ref change).

## 0. Inputs read

- `frontier/dead-ends.tsv:175` (compact-flat production port, UNRESOLVED). A separately allocated 512 KiB flat
  tape tied the pool (0.9979) while IMC bytes rose 19%. Its rescue rule is "place scratch in memory the block
  already owns". Neither candidate here allocates or adds a resident line.
- `vocab/prices.md`, with the corrections and the memory-traffic section:
  - 4.121 B/B in total, of which 2.709 is induced: 1,282 KB read and 1,156 KB written per block.
  - E2: a traffic-neutral body is capped at 8.23 GB/s.
  - Wiring measures 20.42 ms x1 in situ, of which +7.63 ms is backend stall from the cold Links tail.
- `map/prices.md` s(b) note 5: fresh pages cost 1.05 KiB read and 4.12 KiB written per 4 KiB page; populated pages
  cost 4.01 read and 3.99 written (`contended-first-touch/readback/extras.txt`).
- `synth/C/scripts/out/verify_mechanisms_classes.txt` s2: the same W = 10 micro. Pre-zeroing far ahead of use
  writes to cold lines (+0.71 B/B).
- E1 and its check (`synth/C/b-seed-sys-output-l3-evict*.md`): CLFLUSHOPT retirement of output, STOP. Section 4.1
  of the check gives the stage CPI-type route excess in ms x1: mtf 1.47, pass1 3.29, induction 2.54, wiring 7.03,
  chase 4.80.
- `synth/INV1/wiring.md` W2 `AliasedLinks` and its check (c17, REFUTED: Runs and Syms are refusal insurance), with
  the exact repairs V1-V4 (V1 ceiling 3.61).
- `synth/INV1/output-memory.md`: OM1 role-affine pool (ceiling 12.73, realistic 8.27) and OM2 LateBuffer.
- `synth/C/w-feed-w-composition.md` (C.3 fault/DRAM-rate coupling; W1: every 10 GB/s composition contains a
  traffic cut).
- #3936 `research/output-residency`. 95% of a block's own lines are stored to before they are read; in the
  ten-worker replay a block fetches about 16,400 such dead lines from DRAM. CLFLUSHOPT retirement is 1.065
  (STOP). Overlays O1-O4 lay buffers over each other by liveness: tour over the dead queues, symbols, records,
  and the word tape in the links' top. O1-O3 are built as prototypes and queued for the i9; O4 is not built.
- `map/live.md` holds. #3940 holds Pass 1, the run records and `ret_start`. The cards hot-loop-chain-wiring and
  hot-loop-chain-spelling-production are unheld; a handoff touching their files must say so.
- `research/composition-probes/chunk-congruent-placement/README.md:85-97` (L278). A runt truncates `Buffer.pre`, so
  the next full block's `record()` zero-fills the page tape again: 186 of 233 blocks, 40 MB. A separate tape
  vector measured 1.014.
- L280 (calling-thread scratch zeroing): warm zero-fill runs at about 45 GB/s.
- Shipped source:
  - `placed/contiguous.rs` (plan, Pool, LIFO free list);
  - `open.rs` (try_program 3580, wiring kernels 1816-2128);
  - `open/outq.rs` (ThinQ push, push_slow, take_chunk 173-330);
  - `open/out_tail_tour.rs` (N = 96 anchors, page_start 44, chase_pages 967);
  - `open/out_tail_tour/program.rs` (capture: pages = m/256 + N + 2; record's `resize(bytes, 0)`);
  - `open/endpoint/out_scratch_flat.rs:406-530` (hdr and arena layout in `edges`).

## 1. Attribution of the per-worker scratch (PRICED from counts; `scr_attr.py`)

### 1.1 Bytes a block, 233 Open x1 blocks (means)

ThinQ is the exact chunk replay of `QueuesOf::push` on the 16 captures: 2.061 B a retained row touched and 2.911 B
a row of extent. The rest comes from `block-costs.tsv`.

| buffer | live (master) | master KB | #3940 KB | held-out KB | write pattern |
|---|---|--:|--:|--:|---|
| Syms (1 B a symbol) | H..M (#3940: H..C, insurance) | 107.2 | 107.2 | 178.7 | sequential |
| Runs.lit/one bitmaps | M | 26.8 | 26.8 | 44.7 | sequential |
| Huffman tables (6 x 7.1 KB) | H | 42.7 | 42.7 | 42.7 | rebuilt a block |
| run records (2 B) | M..X (insurance) | 140.1 | 0 | 233.7 | sequential |
| ranks' strips Vec (12 B a strip) | P..S | 0 | 38.9 | 0 | sequential |
| ThinQ, lines touched (extent) | P..W | 234.9 (331.9) | 234.9 | 415.4 (544.9) | about 200 interleaved streams |
| word tape (256 + put bytes) | E..S | 141.5 | 141.5 | 127.1 | sequential append |
| hdr: strips + image order (16 ns; 20 ns on #3940) | P..S | 51.8 | 64.8 | 54.8 | sequential |
| arena (16 B a node) | A..S | 123.8 | 123.8 | 146.4 | sequential build, then random |
| bands (8 B) | S..W | 28.4 | 28.4 | 24.7 | sequential |
| **Links tail** [hdr + arena, 4m) | W..X | **280.4** | **267.5** | **607.8** | **random at band granularity** |
| (Links head, over hdr + arena) | W..X | 175.7 | 188.6 | 201.2 | random |
| dictionary (Buffer) | S..Finish | 74.7 | 74.7 | 56.6 | sequential |
| page tape (Buffer, num_pages x 512) | X..Finish | 253.5 | 253.5 | 429.7 | 96 lanes, sequential pages |
| **footprint a block** | | **1,505.9** | **1,404.7** | **2,362** | |

- The worker scratch is 1,177.7 KB and the Buffer 328.2 KB. #3936 measures 1,458 KiB touched a block on one window,
  which matches.
- The peak live set, with insurance kept, is 934.5 KB (master) and 901.4 KB (#3940).
- The held-out rows take census m, strips and bands, with capture ratios for the rest (symbols 0.884 m, maximal
  runs 0.578 m, 2.67 nodes and 37.0 put bytes a strip).

### 1.2 Where the induced traffic comes from (PRICED, with #3936's replay and the W = 10 micro)

- The reuse distance of every scratch line is one Plan + Finish cycle: about 23-25 MB of other traffic against a
  20 MiB L3 (output-memory s1). The scratch is therefore refetched every block. The measured 1,282 KB read a block
  is 85% of the footprint.
- 95% of those lines are dead when fetched: they are stored to before they are read (#3936).
- A dead line costs a DRAM read only because its first store is an ordinary store, and an ordinary store reads the
  line for ownership (RFO). The W = 10 micro shows the difference on this i9:
  - populated pages read 4.01 KiB per 4 KiB written;
  - fresh pages, zeroed by the kernel in the fault, read 1.05 KiB.
- The decoder gets the no-read path in three places today:
  - on all fresh output (the kernel's page zeroing);
  - by accident on the page tape of the 186/233 blocks whose Buffer a runt truncated, since `record()`'s
    `resize(bytes, 0)` is a 278 KB memset just before the chase;
  - on nothing else.
- The Links tail is the clearest case of no relief. Its first stores are wiring's masked band stores
  (`wire_band_avx2`, open.rs:1979) at random destinations. They stall 7.5 ns a line, which is the +7.63 ms x1
  backend stall, and they read 280 KB a block from DRAM.

### 1.3 Placement facts the item asked for (PRICED, `scr_attr.py`)

- Cross-block placement: queue on top of the previous page tape. 0.587 of a block's touched ThinQ lines (0.775
  held-out) lie inside the previous block's tape range, if the tape is written forward from 0 in the work area.
  This is #3936's O1 with the work area rotating through the Buffers by LIFO. It is prior art and is not repeated.
- Word tape inside the links' range (#3936 O4): 0.984 of the word tape (139.3 KB a block) lies inside [0, 4m) when
  it is placed at the arena's end. It is prior art.
- Liveness: on master the run records are insurance from M to X, so nothing can overlay them before the chase
  (the c17 refutation). On #3940 the same holds for Syms through C.

### 1.4 The item's other directions (each is covered by a prior record or fails its own bound)

| direction | finding | binding |
|---|---|---|
| narrower Links | 31-32 bits used (target row and code half) | ExitLinks STOP (w-algebra A3a) |
| narrower page tape | a variable-length code adds a loop-carried dependency to the 96-lane chase | about 35 ms x1 against at most 0.28 B/B |
| ThinQ in run form | thin runs average 1.75 rows, so pairs cost more than ranks | no gain |
| buffer overlays (one buffer from stage to stage) | #3936 O1-O4: 38-56% fewer dead fetches, in an LRU replay | prior art, queued for the i9 |
| fewer live scratch sets, shorter tape live range | OM1/OM2 (INV1 output-memory) | prior art |
| Links over dead Syms/Runs | W2, refuted; V1-V4 repairs at most 6.34 ceiling | insurance |
| Huffman tables, bands, dictionary | 42.7 + 28.4 + 74.7 KB, at most 0.16 B/B even if fully removed | sub-bar |

What the map and these records missed is the read half of a dead line. Every residency body tries to keep dead
lines in cache (overlays, OM1) or to push output out of the way (E1). None of them asks why a dead line is read at
all. The two candidates below remove that read and leave the layout as it is.

## 2. Candidate CD1 `claim-dead-wx`: claim the Links tail before wiring, and the page tape ahead of the chase (CANDIDATE)

**Typed signature.**
- `Claim : DeadRegion -> ClaimedLines`, a new operation.
- Wiring becomes `Bands + ThinQ + ClaimedLines(tail) -> Links`.
- The chase becomes `Links + ClaimedLines(pages) -> Tour`.
- `ClaimedLines` is appended to `synth/types.md`. It is a residency state: the lines of a dead range held in this
  core's caches in Modified state, obtained by one fast-string store pass and value-irrelevant.
- root_sig: Bands+ThinQ -> Links (wire) and Links -> Tour (chase).
- Stages replaced: none. The saving accrues in the wiring and chase stages' route excess (stall), and in DRAM
  reads.

**Mechanism.**
1. **W.** At the start of wiring (`wire_fwd_edges*`, after seal), claim `edges[hot..m]`, where
   `hot = (hdr_words + 4 (init_nodes + 1))` rounded up to a 64 B line, and m is rounded down. `hdr_words` is 4 ns
   on master and 5 ns on #3940. The claim is one fast-string store pass in pieces of at most 64 KiB.
   - Safe form: `fill(0)` on each piece. glibc's memset takes `rep stosb` at 2 KiB and above on ERMS parts; each
     piece stays far below glibc's non-temporal threshold.
   - Fixed form: B5 inline `rep stosb` on the slice's pointer. This removes the dependence on libc dispatch.
2. **X.** In `chase_pages`, keep a claim frontier in pages. When a lane takes page id p and p reaches the frontier,
   claim the next 8 pages (4 KiB) at `page_start(n, p + 7)`. Do this only when `record()` did not just re-zero the
   reserve, which it does when `scratch.len() < bytes`.
3. Nothing else changes: no layout, no allocation, no stage order, and no instruction in any per-row loop.

**Novelty fact.** A dead line is read from DRAM only because its first store reads it for ownership. A
fast-string store takes whole lines without reading them. On this i9 at ten workers, kernel-zeroed fresh pages
read 1.05 KiB per 4 KiB page, against 4.01 for ordinary stores into populated pages. The decoder's scratch is
populated memory, and its largest random-store region, the Links tail, pays the full RFO: 7.5 ns a line, 280 KB a
block. The claim turns about 4,400 random RFO misses into one sequential ownership stream with no data read.

This is a new operation, not a recombination of the 34. No prior record claims scratch lines:
- #3936 and OM1 keep dead lines resident, and E1 evicts output;
- L131 and L254 are non-temporal output stores;
- verify_mechanisms s2 is pre-zeroing far ahead of use, which writes to cold lines;
- L280 removed warm zeroing;
- L278's re-zero is the accidental instance on the tape.

**Exactness: PROVED by liveness.**
- **W.** The claimed range is `edges[hot..m]`.
  - Wiring stores every entry of `[0, m)` before any read. Links is a bijection onto `[0, m)`, and the bands'
    bottom intervals tile `[0, m)`. The tiling was checked exhaustively on all 16 captures (16/16,
    `scr_claim.py tiling_check`).
  - The kernels only store. `wire_band_avx2` uses masked stores, and `fill_fwd_overlap` writes inside the band's
    slice.
  - Nothing reads `edges[hot..m]` between seal and wiring. hdr and the arena lie below `hot`, and the bands and
    ThinQ live in other buffers.
  - The final contents of `[0, m)` are therefore those of the shipped run, whatever the claim wrote first.
- **X.** Every claimed byte is either overwritten by the chase or never read. Finish reads only the codes the
  chase wrote (`seg_tail_len` for each lane's last page). Pages the chase never takes are never read.
- `T.possible` does not apply, since no value artefact is new.
- Refusal paths are unchanged. A capture refusal after wiring falls back to `invert_and_unrle_runs(&s.runs ..)`
  (master) or re-runs the front (#3940). Neither reads `edges` or the tape.

**Counts** (`scr_claim.py`, x1, 233 Open blocks):

| region | lines a block (master / #3940) | x1 lines | claim calls a block |
|---|---|--:|---|
| W, Links tail | 4,382 / 4,180 | 1.021 M / 0.974 M | 1 to 5 (64 KiB pieces) |
| X, page tape (touched / claimed) | 3,626 / 3,990, on 1 - 186/233 of blocks | 0.171 M / 0.188 M | 62 on those blocks |
| shipped re-zero (kept) | 4,343 on 186/233 of blocks | | |

**Charged cost, itemised** (ms x1, master; #3940 in brackets):

| item | count | price | floor / realistic |
|---|---|---|---|
| W claim pass | 1.021 M lines [0.974 M] | 0.41 ns (64 B at 32 B a cycle) / 1.42 ns (L280's 45 GB/s) x 1.3 margin; high 2.88 (0.045 ns/B) | 0.42 / 1.89 [0.40 / 1.80] |
| W call start-up | 233 x 5 | 35 cycles | in the above |
| X claim pass and calls | 0.188 M lines + 2.9 k calls | as W | 0.10 / 0.40 |
| X frontier test | one compare a page take (115,382 x1) | 0 / 0.3 ns | in the above |
| X over-claim (partial last pages, final group) | 364 lines a block on 47 blocks | one added write-back, +4.7 KB a block on average | traffic only |
| **total** | | | **0.52 / 2.29** [0.50 / 2.20] |

**State bookkeeping (charged on every unit).**
- W: two integers a block (`hot`, m), already held at wiring's call. One call on all 233 blocks, including blocks
  where the tail was resident (no saving there; claim cost charged).
- X: one usize frontier per Program, tested at every page take on every block (charged). A flag says whether
  `record()` re-zeroed.
- No subset is identified, so no subset credit needs a whole-set charge.
- The claim adds no random access and no data-dependent branch. Its stores are the line set the stage stores
  anyway, plus 4.7 KB a block of over-claim, which is charged.

**Savings** (ms x1):

| | how | master | #3940 |
|---|---|--:|--:|
| **ceiling** | W: wiring's 7.63 tail stall in full; X: the chase's 4.80 CPI excess in full; f_miss = f_noRFO = 1; floor costs | **11.91** | **11.93** |
| **realistic** | W: 7.63 x attribution 1.0 (direct, wiring s1) x (1 - 1.0/7.49 ns residual at an L3 hit); X: 4.80 x attribution 0.2 x 0.8; costs x 1.3 | **5.09** | **5.17** |
| W alone | ceiling / realistic | 7.21 / 4.72 | 7.23 / 4.81 |
| realistic x the 0.67 realisation factor (#3940's priced-to-realised) | | 3.4 | 3.5 |
| held-out shape, W alone, per x1-equivalent output volume | a 2.2x longer tail (9,497 lines a block); per-line stall carried | ceiling 15.6, realistic 10.2 | |

Traffic: reads fall by 179 KB a block, realistic (f_miss 0.742 from #3936's 16,400 of 22,106, and f_noRFO 0.738
from the micro), or by 327 KB at the ceiling. That is -0.19 / -0.36 B/B, so 4.121 becomes 3.93 / 3.76 B/B.
Write-backs are unchanged except the +4.7 KB a block of over-claim. The fault-rate coupling (C.3, 4.47 ms x1 per
B/B) would add 0.9-1.6 ms x1. It is UNKNOWN in transfer and not credited.

The wall at the one-stage translation is about 4.6 ms (ceiling) and 2.0 ms (realistic) of 135.9.

**Composition** (sub-additive: any body that keeps more dead lines resident leaves fewer for the claim):

| with | effect on CD1 | composed (ceiling / realistic) |
|---|---|---|
| OM1 (removes 0.493 of induced traffic) | CD1 x 0.507 = 6.04 / 2.58 | OM1 12.73 / 8.27 + 6.04 / 2.58 = **18.8 / 10.9**. OM1's realistic excludes wiring, the pool CD1 draws on most |
| #3936 O4 (word tape in the links' top) | the tail lines over the word tape are hot: CD1-W x 0.503 | about 6.0 / 2.6 for CD1 |
| W2 repair V1 (Syms + bitmaps under the tail) | CD1 covers the whole tail without insurance constraints, so V1 is dominated | |
| #3936 O1 (tour over the dead queues) | makes X redundant on the overlapped share; W is unaffected | |
| E1 | STOP at its check (realistic -1.9) | not composed |

**Uncertainty 0.6. Plausibility 0.4.**

PROVED:
- the liveness exactness of both claims;
- the tiling of `[0, m)` by the bands (16/16 captures).

PRICED:
- the counts;
- the claim costs at three measured price levels;
- the traffic, from the measured no-RFO ratio and #3936's dead-fetch share.

UNKNOWN:
1. Whether a user-mode fast-string store on populated, reused pages avoids the read as the kernel's page zeroing
   does. Same microcode, but only the kernel case is measured on this i9.
2. The claim's throughput under ten-worker write-back pressure. The victims' write-backs are the shipped ones,
   moved earlier, but a burst can be throttled by the controller.
3. The residual stall of an L3-hit store, 1.0 ns of 7.49 assumed.
4. The chase's attribution to the tape, 0.2 assumed. The LIFO Buffer and the runt re-zero already keep much of the
   tape cheap.

**Prior records it might repeat:**
- L131 and L254: non-temporal output stores bypass the cache, and the claim does not.
- verify_mechanisms s2 (+0.71 B/B for pre-zeroing): the claim is issued immediately before the stage's first
  store, inside the same reuse window as the shipped RFO.
- L278: its runt re-zero is consistent with the claim; it measures the opposite arm (no zeroing), which is 1.014.
- L280: it removed zeroing of warm lines, which is pure cost. CD1 claims only lines that the shipped run fetches
  from DRAM, and is charged on all of them anyway.
- L175: no allocation and no footprint added.
- W2/c17: no placement, so the insurance binding does not arise.
- #3936 CLFLUSHOPT, about 8 ns a line: the claim costs 0.41-2.88 ns a line and removes a stall rather than adding a
  flush.

**Holds and handoff.** The edits sit in `open.rs` (the wiring call site) and in `open/out_tail_tour.rs` /
`program.rs`. These are the unheld cards hot-loop-chain-wiring and hot-loop-chain-spelling-production, and a
handoff must say so. Nothing draws on Pass 1, the run records or `ret_start`. Both pins were priced (#3940: hdr 5
ns, so the tail is 267.5 KB).

**Witness.**
```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/scr_attr.py     # attribution, ThinQ replay, out/scr_attr.json
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/scr_claim.py    # tiling 16/16, prices, out/scr_claim.json, out/scr_claim.txt
```
- Inputs:
  - `research/cost-map/results/block-costs.tsv` (233 Open);
  - `map/census-data/results/distinct-s20-blocks.tsv` (142);
  - the 16 captures (`captures/MANIFEST`);
  - `bands_census.shipped` (climb C, unchanged).
- Key outputs:
  - master WX ceiling 11.914, realistic 5.088 (W 7.212 / 4.722);
  - #3940 WX 11.933 / 5.175;
  - reads -179.2 KB a block, dB/B -0.194 realistic (-0.358 ceiling);
  - held-out W 15.63 / 10.24;
  - with OM1 6.04 / 2.58.

**Next action.** The cheapest decisive step is one more arm in the existing W = 10 fresh/populated micro, the
`contended-first-touch` micro whose rows give 1.05 and 4.01 KiB read a page. The arm runs on populated pages,
does a user-mode `rep stosb` of each 4 KiB page, then writes the same stores.
- **Kill** if IMC reads exceed 2.0 KiB a page, or if the wall is not at least 25% below the populated arm's
  52.3 ms.
- If it passes, add the W claim as an arm of #3936's `bench-output-residency-i9`: one call before wiring, under a
  switch. Kill if wiring's x1 cycles fall by less than 3 ms, or IMC by less than 0.1 B/B.

## 3. Candidate CD2 `claim-dead-all`: claim every dead scratch region, the traffic form (MARGINAL, kept for composition)

**Signature.** CD1's `Claim` applied to every stored-first region of the Plan:
- the Links tail (W) and page tape (X), as CD1;
- arena and word tape (E): the arena at the start of its build (16 (init_nodes + 1) B after hdr) and the word tape
  in 4 KiB steps off FlatSlice's existing bound test;
- Syms (H), in 4 KiB steps;
- held regions: Runs and bitmaps (M, master), and ThinQ chunks at `take_chunk` (T).
  - T uses the rule "the byte already filled a chunk". On the captures it covers 0.721 of the touched queue lines
    and over-claims 0.115.
  - On #3940 these regions are produced by `try_front`, so this part waits for the holder.

**Novelty and exactness.** As CD1. Each region is stored-first, so the claim is invisible:
- Syms are written sequentially by the Huffman decoder;
- the word tape is appended;
- the arena build stores every node;
- a ThinQ chunk's slots are written before wiring reads them, and holes are never read.

**Counts and cost** (`scr_claim.py`):

| | master | #3940 |
|---|---|---|
| claimed regions | WXEHTM | WXEHT |
| dead lines claimed a block | about 16,900 | |
| claim cost, floor / realistic (ms x1) | 1.79 / 8.00 | 1.45 / 6.70 |
| realistic claim cost by region (ms x1) | W 1.89, X 0.40, E 2.40, H 0.78, M 1.21, T 1.32 | |
| over-claim write-backs (KB a block) | +37.7 | +35.7 |

**Savings.**

| | master | #3940 |
|---|--:|--:|
| ceiling (full CPI excess of mtf, pass1, induction, wiring, chase; floor costs) | 17.02 | 15.89 |
| realistic | 1.18 | 2.12 |
| B/B, ceiling / realistic | -1.109 / -0.588 | -0.911 / -0.481 |

The sequential regions' RFOs are prefetched and mostly hidden. On those regions the claim buys traffic, and its
realistic CPU cost exceeds the stall it removes (E realistic -1.79, H -0.78, M -0.85, T -0.49).

**Why it is kept.** It is a priced traffic cut with no per-line flush and no footprint:
- E2 at the ceiling: 4.121 becomes 3.01 B/B, so the wall floor falls from 102.0 to 74.5 ms, below the 83.9 ms of
  10 GB/s. This is the cut that every 10 GB/s composition needs (w-composition W1).
- E2 realistic: 3.53 B/B (87.4 ms). Composed with OM1, at -0.588 x 0.507 on top of OM1's 2.78-2.80, it reaches
  about 2.5 B/B, under the 2.88 of 85% sustained.

Uncertainty 0.7. Plausibility 0.2.

**Witness.** As CD1: the `WXEHTM` / `WXEHT` rows of `out/scr_claim.txt`.

**Next action.** It rides on CD1's micro. If the user-mode claim reads at most 1.1 KiB a page, re-price the
sequential regions at the measured claim rate. Kill CD2 if that rate exceeds 1.0 ns a line, since the sequential
claims then cost more than they save.

## 4. Conclusion

The map's conclusion holds for visit structure. It missed the read half of the induced traffic:
- the per-worker scratch is about 1.5 MB a block (1.4 MB on #3940);
- 95% of it is dead when refetched;
- its first stores are ordinary, so each dead line is read for ownership.

CD1 claims the Links tail, the one large region with random first stores, before wiring, and the page tape ahead
of the chase. Its ceiling is 11.9 ms x1 on both pins and it is realistically 5.1. It composes with OM1 to about
10.9 realistic and keeps its gain on the held-out shape, where OM1's collapses. CD2 is the traffic form:
- it is the only priced body here whose ceiling alone brings E2's bound under 10 GB/s;
- it is realistic only if the measured user-mode claim rate is near its floor.

Both turn on one cheap micro arm: does a user-mode `rep stosb` on a reused page avoid the read?
