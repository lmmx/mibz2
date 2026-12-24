# INV1 cell: wiring (Bands+ThinQ->Links 2.73, Induced+ThinQ->Links 13.5, Arena+ThinQ->Links 46.16)

Inventor worker of `explore--paid-inversion-climb`, cell **wiring**. Build-free: Python 3 + numpy on the shared
captures only. Pins: decoder `10ffe9de12b6` (`/home/user/scratch/pic/base/src`), #3940 head `3e28f5db`, captures per
`../../captures/MANIFEST.json`, i9 counters `research/cost-map/results/i9-stage-counters.json` (#3718 bundle
`stage-counters-i9/run-20261219T092751Z.tar.gz`, v0.5.33 `3271d52f`, Wikidata x4, 7 reps). Status: **complete**.

Result: two new mechanisms, both below the bar on their own. W2 (Links tail placed over the dead Syms + Runs scratch)
is kept for composition: no added instruction, ceiling 6.76, realistic 2.32 ms x1. W1 (dst-order wiring) is stopped:
it moves the permutation's random side onto the queue, realistic -5.61. The wiring stage is priced at 13.312 ms x1
in the table, but the counters measure 20.42 ms x1 on the direct route. That raises this cell's budgets by 7.1 ms.
The extra 7.1 ms is memory stall (backend), not compute.

## 0. Prior records read for this cell

- `map/stops-c.md` section 5, the wiring-internal group:
  - L249: the pull-form literal-pair patch, ≈10.1 free and ≈4 paid.
  - L250: plain wiring from literal monotonicity, free ceiling 4.3-4.6 ms x1. The "permutation itself" is binding
    (SHARE).
  - L251: literal band coalescing, 3.5-4.0 ns per removed band.
  - L238, L239, L240: width-queue transfer, carried facts, rank-gap streams.
  - L276 (radix-inline-wire) and L277 (wired-link-encoding): link encodings and inline wiring.
  - The group's verdict is that every wiring-internal mechanism is below the bar even when free. The prices behind
    it are replica and OLS prices: 0.214-0.294 ns a row and 3.5-8.65 ns a band, timed on the shipped kernel in
    isolation (stops-c:801-805).
- `map/stops-a.md` L23, L25, L94 and `map/stops-b.md` L117, L137, L138, L145, L180, L186 (and section 9). They cover
  queue layout, links encoding and fused orders. None changes where Links lives in memory or the order of its writes.
- `map/live.md`:
  - #3940 program-retained-ranks holds the direct-route inversion. It changes the MTF -> Pass 1 scratch: on head
    `3e28f5db`, `runs::ranks::try_front(&b, &mut s.runs, &mut s.rle, k)`.
  - #3925 M3 (AVX2 aa wiring, draft) is a recombination of r7a `wire_band_avx2` with AA collection.
  - The unheld card `hot-loop-chain-wiring` owns the wiring loop, so a handoff must name it.
- `synth/INV1/bands.md` C1/C2, `synth/INV1/induction.md` IND-STOP/IND-1 and `W00/seed-seed-words.md` pick 3
  `aa-interval-fused-sealwire` (sub-bar ≈7.6). That pick notes that the AA predicate is what forces the scalar kernel.
- `synth/C/b-seed-sys-output-l3-evict.md`:
  - E1 EvictOutput: ceiling 25.15, realistic 10.67. It credits wiring's route excess among the recovered stages.
  - E2 STOP: 4.121 B/B at 75% of 33.9 GB/s gives a 102.0 ms wall bound, and 10 GB/s needs 3.39 B/B or less.
  - The measured induced traffic is 2.709 B/B: one 1.2 MB per-worker scratch read and written back each block.
- `frontier/dead-ends.tsv:175` (compact-flat production port, UNRESOLVED) says, verbatim: "a rescue must place scratch
  in memory the block already owns (OSF)". `:188` (fill-free-construction, KILL) found that the links fill never
  runs in production workers.
- Evidence searches with no record found: `SymBuf`, `overlay`, `alias edges`, `edges tail`, `dst order`,
  `bottom order`, `pull wiring`, `RFO`, `prefetchw`. The overlay hits are A6b's arena-in-edges, which is the current
  layout, and CompactFlat's separately allocated tape.

## 1. Reference: what the shipped wiring does and costs

**Code** (`map/code.md` 5.9; `open.rs:1331`, `:2128`; `outq.rs:640-760`, `:1114`):
- On the direct route `collect_aa = rle_meta.enabled && valid && !wide`, so the kernel is scalar
  `wire_fwd_edges_aa`.
- For each band in seal (k) order it calls `ReaderOf::wire` -> `fill_fwd_overlap` -> `fill_fwd_overlap_branchless`.
  That is a loop of 8-wide fills with an overlapping tail, a 4..7 path and a 1..3 path.
- It then runs the AA test on `edges[dst]` and `edges[dst+span-1]` against `ret_start[a]..ret_start[a+1]`.
- Queue reads are sequential per byte (u16 ranks in 2,048-B chunks of 1,008 usable ranks, epochs from
  `Spill.cuts`). The `edges[dst..dst+span]` stores land at scattered `dst`.
- #3940's head runs the same kernel (`git show 3e28f5db:src/open.rs`).

**In-situ price** (PRICED from the counters; `scripts/wire_price.py`, `out/wire_price.txt`):

| v0.5.33 wiring, ms x1 | total | retiring | bad spec | frontend | backend | instructions x1 | mispredicts x1 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1T | 10.45 | 4.15 | 4.39 | 0.58 | 1.33 | 91.1 M | 1.36 M |
| 10T stream | 12.06 | 4.45 | 4.74 | 0.66 | 2.21 | 91.2 M | 1.37 M |
| **10T direct** | **20.42** | 4.84 | 5.08 | 0.66 | **9.84** | 101.6 M | 1.47 M |
| 10T direct, 32B build | 20.69 | 4.99 | 5.12 | 0.65 | 9.94 | 104.7 M | 1.46 M |

- **Correction.** The table's 13.312 is 0.65 x 20.48, a paper discount for `wire-branchless`. The AVX2 branchless
  kernel does not run on this route at 0.5.35 or on #3940. The source shows no wiring change on the route since
  0.5.33, so the central in-situ price is **20.42 ms x1**, range [13.3, 20.7]. The 0.5.35 split is UNKNOWN.
- **Where the time goes.** Direct minus stream is +8.37 ms x1:
  - backend +7.63 (9.22 ns a band);
  - bad speculation +0.34;
  - +10.4 M instructions, the AA collection.
  - 1.78 mispredicts a band. Callgrind on b51 puts 76% of them on span-dependent branches (n>=8 loop exit 0.80,
    n>=8 0.41, n>=4 0.14, slow path 0.27, AA 0.23 a band).
- **The memory excess.** It is specific to the 10-worker direct route, at equal instructions per row.
  - The excess is backend (memory) stall: 11.89 ns a band in total, of which 9.22 ns is excess.
  - This is the scratch-refetch pathology that E1 measures (2.709 B/B induced): the Links tail that wiring is the
    first to touch is a block old and gone from L3.
  - The per-band prices behind L250/L251 (0.214-0.294 ns a row, 3.5-8.65 ns a band) were timed on the kernel
    outside the 10-worker direct pool, where this excess does not exist.
- **Corrected cell budgets** (replaced stages minus the 10.58 bar):
  - Bands+ThinQ->Links **9.84** (table 2.73).
  - Induced+ThinQ->Links **20.61** (table 13.5).
  - Arena+ThinQ->Links: the corrected eliminate 18.2-24.6 + 10.766 + 20.42 - 10.58 = 38.8-45.2 (table 46.16).

**Census** (`scripts/wire_census.py`, `out/wire_census.txt`; 8 x1 + 8 distinct blocks; band lists reproduce the
reference rows exactly on 16/16, checked inside `bands_census.shipped`):

| per band, x1 sample (distinct) | value |
|---|---:|
| rows | 41.2 (40.5); x1 table 32.1 |
| span 1-3 / 4-7 / 8-16 / >16 | 0.228 / 0.123 / 0.208 / 0.441 |
| Links lines touched, shipped (scattered) | 3.52 (3.47); 0.94 of them a second touch of a shared line |
| Links lines, dst order (sequential, each completed once) | 2.58 (2.53) |
| LRU screen, Links alone, shipped: L1 misses / band, L2 misses / line | 2.89 / 1.043 |
| ThinQ lines / band: k order (sequential, compulsory) / dst order L1, L2 misses | 1.32 / 1.60, 1.37 |
| bands straddling a chunk end / an epoch cut / AA bands | 0.027 / 0.022 / 0.048 |
| Links tail (first touched by wiring in the block) | 54.0% (63.0%) of Links |

The LRU screen is UNKNOWN class. It ignores every other access, so it compares orders only and is never a time.

## 2. Candidates

### W2. Links tail aliased over the dead Syms + Runs scratch (new representation; kept for composition)

- **Signature.** Syms, Runs (dead after Pass 1's refusal decision) + Bands + ThinQ -> **AliasedLinks**. That is the
  same `edges[..m]` values, with the tail's addresses lying over the memory Syms and Runs occupied in this block.
  - root_sig: `Bands+ThinQ->Links` (placement only).
  - Replaces no stage. It changes where `Scratch.runs` and `Decoder.syms.bytes` live: inside the edges allocation at
    a fixed offset X = 256 KiB.
- **Mechanism.**
  - One per-worker allocation holds `edges`, and the Runs (2 B a record) and Syms (1 B a symbol) buffers start at byte
    offset X inside it.
  - Before refusal, Pass 1 writes only the strips `edges[..3ns]`, 12 B a strip. The 5ns retained-ranks header comes
    later, in finish_with. X clears even 20 B a strip on 16/16 blocks (`safe256`); at the map's largest ns, 5,264,
    that is 105 KB.
  - Syms go at [X, X + nsym), and Runs at X + nsym, which is known when Huffman ends and before MTF writes.
  - finish_with's image order and arena nodes may overwrite the dead region past X. Wiring then writes `edges[..m]`
    in the shipped order with the shipped kernel. No instruction changes.
- **Live ranges, within one Plan on one worker.** Syms: Huffman -> MTF -> (refusal fallback) -> end of Pass 1.
  Runs: MTF -> Pass 1 -> (refusal fallback) -> end of Pass 1. Links: wiring -> capture/chase, then dead after Plan
  (`map/code.md` 13). They are disjoint. The next block's Huffman starts only after this block's Plan.
- **Why it is cheaper.**
  - In the shipped layout the Links tail [4·hot, 4·m) (54% of Links) and Syms + Runs (dead 0.99x the tail's size)
    are separate per-worker regions.
  - The 10-worker direct route reads and writes back the whole per-worker scratch every block (2.709 B/B measured).
  - Aliasing makes the tail lines ones that MTF and Pass 1 touched earlier in the same block. They sit at a short
    reuse distance in L3 or L2 instead of a block-old DRAM refetch, and one 64-B read plus one write-back a covered
    line disappears.
- **Exactness: UNKNOWN until audited.** There is no Lean statement, because this is a placement change. It holds iff
  no reader of Syms or Runs runs after the first write past X: finish_with's arena on large-ns blocks, then wiring.
  - Known readers, all before that write: MTF, Pass 1, the Pass-1 refusal fallback (`open.rs:729`; it regenerates
    runs from symbols), and CompactSymbols' persisted scalars (`Plan.crc`, `orig_ptr`). `map/code.md` 5.4 says
    records are dead after Pass 1 on this route except for the refusal fallback.
  - The later fallbacks read hdr, strips and image order, not Syms or Runs: tape overflow -> `induced_inline_short`,
    `wide`, `wire_xor_edges`, and capture refusal. This must be checked arm by arm, including tests and the 32B build.
  - On #3940 the dead MTF -> Pass 1 scratch is `s.runs` with `ranks` (`runs/ranks.rs`). Its size and lifetime differ,
    so the coverage must be recomputed there. W2 places #3940's buffers and does not produce Pass 1 outputs, records
    or ret_start (live-hold rule), but it touches the scratch #3940 changes, so it lands after or on #3940.
- **Counts** (`scripts/wire_alias.py`, `out/wire_alias.txt`):
  - Tail = 54.0% (x1) / 63.0% (distinct) of Links bytes. Dead Syms + Runs = 0.989 / 0.809 of the tail.
  - Covered share of the tail by X: 128 KiB 0.539/0.470, 192 KiB 0.682/0.594, **256 KiB 0.755/0.714**,
    320 KiB 0.697/0.778.
  - Per block the tail ranges from 54 KB (b1) to 725 KB (b270, ns 568).
- **Charged cost, itemised** (all classes; the whole set is charged):
  - Instructions, branches, mispredicts: **0**. The kernel, order, queue and AA collection are unchanged.
  - Allocation: once a worker. The capacity is max(arena_words, m, X + runs_cap + syms_cap). RSS falls: the separate
    371 KB + 200 KB maxima fold into the edges allocation.
  - MTF and Huffman stores: the same count. Their lines were last touched by the previous block's chase instead of
    its Pass 1, which is not older. Charged 0, no credit.
  - Arena nodes past X: the same stores, lines warm instead of a block old. Credited ≤ 1.0 ceiling / 0.3 realistic.
  - Downstream (chase, capture): the same edges values and addresses for [0, X). 0.
  - Fallback, RLE1, CRC, first touch: unchanged. 0.
- **Bookkeeping.** The state that keeps the result exact is the liveness order: no Syms/Runs reader after the
  arena's first write past X, and no writer of the next block's Syms before this block's Plan ends.
  - The shipped worker runs Huffman inside its own Plan.
  - A Huffman/chase co-schedule (`b-seed-sys-chase-huff-coschedule`, HuffCursor) would write block i+1's Syms while
    block i's Links are live. That candidate and W2 exclude each other unless the co-scheduled SymBuf stays
    separate, which costs W2 the Syms share of coverage. The only enforcement is a static audit and a debug assertion on the refusal arm.
  There is no per-unit work and no subset credit: coverage is counted on all 16 blocks, including b1, where the
  tail is small.
- **Saving.**
  - **Ceiling 6.76 ms x1**: the covered share 0.755 of the whole +7.63 backend excess, plus 1.0 arena.
  - **Realistic 2.32 ms x1**: half the excess is tail RFO, a covered line keeps 30% of its stall, arena 0.3.
  - Low 0: the excess is loaded-L3 latency, not tail RFO.
  - Not credited (UNKNOWN, outside the stages it touches): the DRAM round trip removed is 86.7 MB x1 =
    **0.413 B/B** of the 4.121 B/B call (to 3.708), and the E2 traffic bound moves from 102.0 to 91.7 ms wall.
- **Composition.**
  - Disjoint from M3 (#3925, recombination: retiring x0.402, bad spec x0.608, ≈4.88 ms x1 bound). The composed
    ceiling is 11.64 against the 10.58 bar; realistic about 5.
  - Sub-additive with E1: EvictOutput keeps the scratch in L3, which is the same lines' residency. Do not add W2's
    excess share to E1's recovered-wiring credit (E1 already counts wiring route excess 33.83 ms x4).
- **Uncertainty 0.6. Plausibility 0.15** that the composed W2+M3 clears the bar. W2 alone is 0, sub-bar.
- **Prior records:**
  - OSF (`out-scratch-flat`, the tape in dead output) is the same liveness-placement idea, applied to the tape.
  - CompactFlat (`dead-ends.tsv:175`): a separately allocated tape lost to DRAM. Its stated rescue is this
    principle.
  - A6b edges-overlay: the arena in edges, the current layout.
  - It repeats no STOP. It does not reopen E2, which applies to bodies whose traffic stays above 3.39 B/B: W2 alone
    leaves the call at 3.708.
- **Novelty.** A new representation (placement) of Links, `AliasedLinks` (`synth/types.md`). Every earlier wiring
  record changed the encoding, order or kernel, never which memory the stores fall on. The fact that makes it
  cheaper: Syms + Runs and the Links tail have disjoint live ranges within a Plan, are nearly the same size (0.99x),
  and each is refetched from DRAM every block on the 10-worker direct route.
- **Witness.** In `research/explorations/paid-inversion-climb/synth/C/scripts/`, run
  `python3 wire_alias.py > out/wire_alias.txt; python3 wire_census.py > out/wire_census.txt; python3 wire_price.py`.
  - Inputs: the 16 captures under `/home/user/scratch/pic/captures` (MANIFEST pins) and
    `research/cost-map/results/i9-stage-counters.json`.
  - Key outputs: cov256 0.7552 (x1) / 0.7135 (distinct), tail_per_links 0.5400 / 0.6303, safe256 16/16; backend
    excess +7.63 ms x1; ceiling 6.76, realistic 2.32; 0.413 B/B.
- **Next action** (cheapest step that raises or kills it):
  1. A build-free audit of every reader of `syms`, `pos256` and `runs` after Pass 1, on master `10ffe9de` and
     #3940 `3e28f5db`, including the refusal, fallback and test arms. This kills it if any reader is live past X.
  2. The coverage recomputed for #3940's `ranks` buffer.
  3. Only then one native in-situ 10T direct stage-counter A/B: wiring backend and IMC B/B, X = 256 KiB against
     separate buffers. It kills W2 if wiring's backend falls by less than 1 ms x1 or IMC by less than 0.2 B/B.
  - That build is the principal's call. The wiring loop's card is `hot-loop-chain-wiring`; the MTF -> Pass 1 scratch
    belongs to #3940's owner.
- **Verdict: marginal.** Below the bar alone; kept for composition with M3 and with E1 (sub-additive).

### W1. Dst-order line-complete wiring, `DBands` (new representation; STOP)

- **Signature.** Arena (final) -> DBands (bands in bottom order: dst, k start, byte, code) + ThinQ (with a per-byte
  chunk table) -> Links, plus `aa_bands` bucketed by byte.
  - root_sig: `Induced+ThinQ->Links`.
  - Replaces: the seal's emission order and the wiring kernel's access order.
- **Mechanism.**
  - A top-coordinate pass over the final top list.
  - The bottom list walked in order. Each node is split at the byte ends of its k range (a byte lookup a node) and
    emits its pieces.
  - Wiring gathers `q[k0..k0+span]` from byte a's chunk (`tab[a][o/1008]`, epoch from cuts) and writes `edges`
    sequentially, so each line is completed once (and could be RFO-free).
  - AA bands are bucketed by byte afterwards.
  - Exactness: PROVED by construction, since it is the same (k, d, code) set written in a different order
    (Links = Q∘D⁻¹ is order-independent). No Lean cite is needed beyond the band partition's exactness, which the
    census checked on 16/16.
- **Counts** (`wire_census.py`):
  - Links: L1 misses 2.89 a band (scattered) become 2.58 sequential lines a band.
  - ThinQ: 1.32 compulsory sequential lines a band become **1.37 L2-missing random lines a band** (1.60 L1). The
    queue's 287 KB working set exceeds L2.
  - Split nodes 0.017, AA 0.048, chunk straddles 0.027, epoch straddles 0.022.
- **Charged cost** (whole set): queue gathers 1.37 x (1.33 L2-MLP | 4.45 L3-MLP) ns a band; top pass (1.0 | 2.17 a
  visit) and byte lookup (0.5 | 2.0) a node; chunk/epoch seek (0.5 | 1.0) a band; AA bucket (2 | 4) an AA band.
  That totals **3.22 ceiling | 9.42 realistic** ms x1.
- **Saving.** The backend excess removed (all 7.63 | half) minus that cost: **ceiling +4.41, realistic -5.61 ms x1.**
- **Binding cost: SHARE**, as in L250. Links = Q∘D⁻¹ is a permutation at band granularity, so one side is random.
  The shipped order puts it on the stores. Dst order moves it onto 1.37 L2-missing queue lines a band, and loads
  that do not block retirement still cost about what the in-order store commit did. W2 removes the cold-line cost
  without moving the permutation, so W1 is dominated.
- **Rescue:** the random side must fit L2. That needs a queue under about 128 KB a block, at most 1.1 B a retained
  row (u16 ranks are 2 B), so none inside the cell.
- **Uncertainty 0.5, plausibility 0.03.** Novelty: new representation `DBands`; no dst-order wiring is on record.
  OpenLF wrote L-order edges with a backward walk, a different permutation, and regressed 1.065 on the i9.
- **Witness:** `python3 wire_census.py; python3 wire_price.py` (same directory and inputs). Key outputs:
  dq_l2miss_band 1.3689, kq_l1miss_band 1.3186, ship_e_l1miss_band 2.8928, d_lines_band 2.5771; W1 ceiling 4.41,
  realistic -5.61.
- **Next action:** none. It returns only with a sub-128 KB queue representation.
- **Verdict: stop.**

## 3. Cell conclusion

- **What the map missed here.** The wiring stage is 20.42 ms x1 in situ on the direct route, not 13.312. The
  difference (+7.63 ms x1 backend, 9.22 ns a band, at the same instructions as the stream route) is the cold Links
  tail of the per-worker scratch refetch. It is not visit structure or compute.
- Every wiring-internal STOP (L249-L251, L276-L277) was priced on isolated-kernel rows that never see this excess.
  So the conclusion "no single change of visit structure clears the bar" stands, but its wiring budgets were 7.1 ms
  too small.
- The new budget is reachable only by placement or residency, with no added visits:
  - W2 does it at zero instructions: ceiling 6.76, realistic 2.32 ms x1, and 0.413 B/B of DRAM traffic not credited.
  - Its composition with the M3 recombination (≈4.88) has a charged ceiling of 11.64 against 10.58, realistic about
    5. It is sub-additive with E1.
- **No single new body in the cell clears the 10.58 bar.**
  - W2 is bounded by the backend excess times its coverage: 0.755 x 7.63 + 1.0 = 6.76.
  - W1 is bounded by the conserved permutation: random queue lines at 1.37 a band.
  - Bands+ThinQ->Links stays dead at the table price (m x wire_row 5.69 > 2.73). At the corrected price, 9.84 ms of
    budget is open, but only to bodies that remove backend stall, and those are bounded by W2's ceiling.
