export const meta = {
  name: 'uc-w2-spi-constructor-and-closures',
  description: 'UC intermediate W2: SPI consumer check + two exact constructor kernels (E1) + retained-set frontier; S2-S5 closures; W1 held-out verification; destination ledger -> checks -> rescue critic -> ranking',
  phases: [
    { title: 'Invent', detail: 'ten workers: SPI consumer/constructor kernels and frontier, four closure tests, W1 held-out verification, destination ledger' },
    { title: 'Check', detail: 'integrated adversarial SPI check (held-out, malformed, independent E1); conditional checks elsewhere' },
    { title: 'Rescue', detail: 'one critic tries to find the escape each STOP missed' },
    { title: 'Rank', detail: 'rank, native-lane admission, closure status, W3 seeds' },
  ],
}

const W = 'research/uc-intermediate/waves/W2'
const ROOT = '/home/user/mibz2'
const UC = `${ROOT}/research/uc-intermediate`
const PRIOR = '/tmp/claude-0/s/999598212557/scratchpad/prior'
const DATA = '/tmp/claude-0/s/999598212557/scratchpad/uc/data'

const PREAMBLE = `You are one worker in wave W2 of an algorithm-discovery campaign in the mibz2 repository (a Rust bzip2 decoder), working tree ${ROOT}, branch claude/focused-mayer-sr9l03. Campaign question: what cheaper EXACT intermediate representation can replace substantial parts of Open's construction AND inversion altogether, i.e. whose construction plus consumption costs less in combination than the shipped route, especially on blocks with many short repeated contexts. Not: making the shipped constructor marginally cheaper. Destination: public Rust decode_parallel, Wikidata x4 (838,800,784 fresh contiguous bytes) in 83.88 ms at ten workers on an i9-10900K, vs 125.77 ms in 0.5.38.

READ FIRST (all under ${UC}/):
- README.md (rules 1-9; evidence classes E0 exact capture counts, E1 deterministic Callgrind/Cachegrind simulation, E2 VM timings which may only REJECT, E3 prior i9 measurements; cloud wall times are never performance evidence).
- model/MODEL.md (FROZEN cost model: units x1 ms, conversion 0.385 ms wall per x1 ms single / 0.322 composed, bar 9.80 ms x1 net, destination gap 108.8-130.1 ms x1, stage table s1, unit prices s2, charging rules s3, traffic cap and frozen traffic-credit rule s4, controls s5, closure atlas s6, forecast form s7) INCLUDING its append-only Corrections (removed-visit credit is 1.956 ns when links stay wired; L3 4.45 ns already includes ~3.15 MLP lanes; LZ77 K units).
- model/CLOSURES.md (closure rows W1 added) and waves/W1/RANKING.md (W1 ranking, cross-angle findings, W2 seeds S1-S5, completeness critique). W1 angle files waves/W1/<angle>.md and their scripts are reusable inputs.
- map/open-route.md (source-cited map of the shipped route; s0 has ten pricing facts).
- census/out/base-x1-all.tsv, base-distinct-all.tsv (exact per-block census; columns in census/base.py).
- model/inputs/ (prior decision note, price vocabulary with corrections, lessons, calibration verdict, STOP maps, 0.5.38 traffic ledger).
- Prior inversion-discovery campaign: git -C ${PRIOR} show ph:research/inversion-discovery/MANIFEST.md, ph:research/inversion-discovery/principal/notes.md (P8-P12: measured interval-walk floors on the VM: P9.3 AVX2 gather 2.70-2.85 ns/lookup, P11.1 gather-free K-T16 1.99-2.08 ns/lookup, P10.2 serial walk ~6 ns/step + 15-20 ns per band start; "every interval-walk or select price used in a ledger should be at or above the K-T16 floor" unless you change the OPERATION, and you must say how), rounds/R*/... Paid inversion climb at ref kd. Find files with  git -C ${PRIOR} ls-tree -r --name-only ph | grep TERM . Shared evidence search:  cd ${ROOT} && python3 frontier/tools/frontier.py evidence "TERM"  (slow; matches are leads, not verdicts).

CAPTURES (analysis oracles; any decoder use must charge acquisition): python module ${UC}/tools/blocks.py (UC_DATA default ${DATA}). Raw files: ${DATA}/<sset>/bNNNN.{L,T} (u8) and bNNNN.{sa,lcp} (u32 LE), NNNN = ord, 4 digits; ${DATA}/<sset>/manifest.tsv columns ord idx n primary crc runs records. Example:
  cd ${UC} && python3 -c "import sys; sys.path.insert(0,'tools'); import blocks as B; tr,he=B.split('x1'); b=B.load(tr[0],'x1'); print(b.n, b.p, len(b.L))"
Block API: b.L, b.T, b.sa, b.lcp, b.runs() -> (start,len,byte) maximal L runs, b.C(), b.psi(), b.lf(), b.F(), b.isa(), b.open_retained(limit=16), b.tour(mask) -> (rows in tour order, times, return-word lengths). psi[j] = L-row of F-row j's occurrence (stable); x_0 = p, x_{t+1} = psi[x_t]; T[t] = F[x_t]; LF = psi^-1. Sets: x1 = 233 Open blocks of corpora/wikidata.bz2 (TRAIN = B.split('x1')[0], ord < 117; HELD = [1]); distinct = 119 blocks of corpora/wikidata-distinct.bz2 (DEV = ord % 50 == 0; HELD = ord % 50 == 25). The machine has 4 cores and ~9 other workers run concurrently: explore on 8-24 blocks, final counts on full TRAIN, keep single runs under ~15 minutes, use at most 2 processes.

E1 METHOD (when you measure a kernel): an isolated Rust crate under your own output dir with its own CARGO_TARGET_DIR inside it (target/ is gitignored), release profile, no CPU-specific target features beyond what the shipped decoder may use (x86-64 + AVX2 is allowed; no PGO). Safe Rust preferred; if you use unchecked indexing for realism, also run a checked build for exactness. Run valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 with --LL=262144,4,64 (i9 L2) and again with --LL=2097152,16,64 (ten-worker L3 share), measure ONLY the region of interest (separate binary modes, or subtract a setup-only run), and convert with a stated formula: cycles ~= Ir/4 (4-wide issue peak; say if your loop is latency-bound instead) + D1 misses x L2 hit + LL misses x the MODEL s2 price at the right residency (MLP-inclusive; do not divide again) + mispredicts x 3.65 ns, at the MODEL's ns per cycle. Cachegrind models neither MLP nor prefetch: state the direction of every such bias. VM wall timings may only reject. The prior P10 addendum (principal/notes.md) is a worked Cachegrind-at-i9-geometry example.

HARD RULES: Exact output and memory safety are non-negotiable; every body needs an exactness argument and a malformed-input plan (refuse/fall back where Open does; charge fallbacks). No PRs, CI, hardware runs, git commits/pushes/branch changes, or edits outside your own output paths (the principal commits the wave). No changes to src/ or master. Do not build or run the main crate's benchmarks. Inventors never read HELD; checkers read HELD only after reproducing TRAIN and after the forecast is FROZEN. Name mechanisms, not models; no model names in files. Price the CONSTRUCTOR FIRST and charge every indirect access, allocation, zero fill, guard, construction step, ordering transformation (sorts, scatters: MODEL radix pass 2.85-4.1 ns a record at L2/L3) and downstream cost (spelling, tape, edited_length/RLE1, CRC tiling, first touch, working set beside the fresh output). No free ranks, anchors, parses, SA samples, LCPs or oracle metadata. Before opening a family, read the closure rows (MODEL s6 + CLOSURES.md) and prior STOP files it touches, state their exact assumptions, and reopen only with new evidence or a genuinely different operation that escapes the binding cost. Prefer depth over breadth. A clean, well-evidenced STOP with a new invariant is a valuable result. Files must be self-contained: inputs, formulas, counts, witness commands, decisions, counterevidence, next questions.`

const SPI_CONTEXT = `SEPARATOR-PARSE INVERSION (SPI), the only W1 object with a destination-scale ceiling (waves/W1/interval-maps.md, scripts waves/W1/interval-maps/{ivm.py,spi_build.py,fwd_build.py,pricing.py}). For X_c = {x : L[x] = c} + p (c = ','), Psi_X (first return of psi to X) is an interval exchange of [0, V) in X-rank coordinates (Q' = id): it is the psi of the comma-parsed word-level BWT. TRAIN pooled: V/m 0.2723 (7.234 M visits x1 vs Open's m = 26.57 M), 0.0585 m pieces (6,515.8/blk vs Open 0.5552 m), D 3,619 distinct words/blk, Lambda 153.1 KiB/blk of distinct-word bytes (Open 30.6), links 119 KiB/blk, LONG (>16 B) share 0.840. W1 consumer 31.50 [26.51, 39.05] ms x1 (wiring 14.98 = 7.234 M rows x 0.214 + 1.553 M pieces x 8.65; chase 6.15 = 7.234 M hops x 0.85 on L2-resident links; tape/edited_length 1.09; spelling 9.28), removed 127.12 [106.22, 131.32] (arena 9.8 + eliminate 21.4 + seal 10.8 + wiring 20.42 + tape 4 + chase 29.2 + spelling per event 31.5), fixed constructor terms 34.2 (row->run index 8.6, final piece sort 5.44, piece seal 1.553 M x 13.0 = 20.19), free-constructor ceiling +61.4 (UNCHECKED). Constructor law I2: cells >= max(r, N_frag); forward (psi direction, prefix trie of words) 1.838 r = 28.58 M x1 events, prefix-trie nodes 1.235 r; backward 3.500 r. Run forest I4: 92.96% of L runs have their whole LF image in one L run; 90.75% of psi pieces have their whole image in one next-step psi piece; forward non-jumped events 0.601 r. W1 priced events at the P9.3 random-access price (3.5 [2.85, 6.0] ns) and the dictionary by trie walk (37.4 M B x1 x 1.1 ns = 41.1 ms) or by chain segments (14.66): B1 -98.94, B2 -63.63 [-267.68, +5.88]. Pass condition (RANKING S1): with W1's numbers the WHOLE constructor must cost <= 127.12 - 31.50 - 9.80 = 85.8 ms x1 all-in (cells + trie + dictionary <= ~51.6 if the fixed terms stay at 34.2); recompute this budget from the CHECKED consumer once it exists. Prior measured floors that bind any lookup-based schedule: K-T16 1.99-2.08 ns/lookup (VM), P9.3 gather 2.70-2.85; MODEL radix scatter 2.85-4.1 ns a record (L2/L3). At those prices SPI is dead; a kernel survives only with a genuinely different operation (sequential merges, run-id-direct transitions without search, L1-resident per-bucket tables, no per-cell scatter) whose E1-measured all-in price per cell is <= ~1.0-1.8 ns.`

const ANGLES = [
  { key: 'spi-consumer', group: 'spi', brief: `${SPI_CONTEXT}

ANGLE: CHECK THE SPI CONSUMER CEILING (adversarial, do not anchor on W1). Rebuild the SPI(',') consumer price and the removed-cost ledger from MODEL s1/s2 and map/open-route.md, then MEASURE a consumer kernel in E1. (1) Removed ledger: for each stage claimed removed (arena, eliminate, seal, wiring, tape/edited_length, chase, spelling per event) confirm from the route map that SPI really removes it, and what SPI must ADD that W1 did not charge: front queue pushes become run records (front code at map/open-route.md: what does the #3940 front write, can it write 8 B run records at equal price?); RLE1: Open's edited_length folds RLE1 count bytes into dictionary codes (map s0 item 7, interval_rle.rs:387-710) so emit writes post-RLE1 bytes; SPI words must be edited the same way (quartets crossing word boundaries? ~52 quartets/blk) or pay a separate unrle pass (P11.2: 0.33-0.37 cycles/B VM); anchors and the 12-lane chase over V links (96 anchors in X-rank order: no text positions needed?), page tape and per-segment output offsets; CRC tiling; refusal/fallback paths; long words >64 B (0.386 M x1 visits at 9.6-14.1 ns); the dictionary's residency (153 KiB vs 30 KiB measured le32/le64 prices). (2) E1 kernel: an exporter (python, from spi_build.py/fwd_build.py output) writes exact pieces + dictionary for >=3 TRAIN blocks (include a distinct DEV block); a Rust consumer wires iota links per piece, chases 12 lanes from anchors, spells into a FRESH output buffer, and asserts output == T (and the block CRC after RLE1 if you handle it). Measure Ir, D1/LL misses and mispredicts per visit and per byte; measure Open's comparable consumer work the same way if feasible (e.g. reimplement Open's wiring+chase+spell over Open's retained set and dictionary from the captures) so the comparison is like for like. (3) Also price the COMPOSITION variant's consumer (keep Open's constructor, induce Psi_X from Psi_R: removed is only wiring+tape+chase+spelling = 85.12). Deliver: checked consumer x1 ms [lo, hi], checked free-constructor ceiling, and the CONSTRUCTOR BUDGET every SPI constructor must meet to clear 9.80 (state per class if you check more than ','). Kill condition: ceiling < ~30 ms x1. Body key 'SPI-consumer' (constructor_ms = 0 with the ceiling as net; mark verdict 'candidate' only if the ceiling is >= 30 with every cost charged).` },
  { key: 'spi-cell-kernel', group: 'spi', brief: `${SPI_CONTEXT}

ANGLE: AN EXACT SPI CONSTRUCTOR WHOSE CELL EVENTS RUN AT SEQUENTIAL PRICES. Build Psi_X for X = {L=','} + p from run records (start, len, byte) in row order plus p (charge every derived table: per-byte run lists in rank order, C, per-run F-bucket and LF start, prefix sums, all in sequential passes). Output: pieces (domain X-rank, image X-rank, width, word id), word lengths and the dictionary bytes, exactly. Try at least two schedules and keep the best: (i) level-synchronous sorted batches (cells of depth d in F-row order; psi increases inside an F-bucket so images from one source bucket are monotone; price whatever merge or scatter re-sorts each level); (ii) bucket-grouped worklist (256 per-F-bucket queues; drain one bucket at a time so its run list and rank->run index slice are L1/L2-resident; children appended to target-bucket queues; rounds until empty); (iii) anything better (e.g. depth-first per source run with no scatter). Dictionary materialisation is a must-price term (W1: 41.1 ms by trie walk, 14.66 by chain segments): try e.g. a DFS over the prefix trie with a path stack and one copy per word, or emitting words in an order that makes them suffixes/prefixes of each other. Read the prior P8/P9/P10/P11.1 notes first and state exactly why your per-cell operation is not the K-T16 lookup (1.99-2.08 ns floor) or a radix scatter (2.85-4.1). Verify exactness by spelling T from your output (tour over Psi_X) on every block you run (all TRAIN for the final counts, fast mode without Cachegrind). E1 on >=3 TRAIN blocks + 1 distinct DEV block as in E1 METHOD; report Ir/cell, D1 and LL misses/cell, mispredicts/cell, and the converted all-in constructor x1 ms [lo, hi] for ','; re-derive the fixed terms (index, sort, seal: is a 13 ns piece seal needed for 6.5 K pieces/blk?). Pass: whole constructor <= consumer ceiling - 9.80 (use W1's +61.4 + 34.2 room, i.e. <= ~85.8 ms x1 all-in, until the parallel consumer check reports); kill if cells alone cost >= ~1.8 ns a cell all-in. Report the working set per block and whether WS + 0.88 MiB output fits the 2 MiB L3 share.` },
  { key: 'spi-forest-kernel', group: 'spi', brief: `${SPI_CONTEXT}

ANGLE: AN EXACT SPI CONSTRUCTOR OVER A RUN GRAPH BUILT BY ONE SEQUENTIAL MERGE, WITH FAST-FORWARD. Hypothesis to test: every run's psi-image targets can be computed in O(r) SEQUENTIAL work, not one random lookup per run (W1 B2 priced 15.55 M x 2.85 ns + path compression 21.16). The image of psi piece k (F-rows [LFstart_k, LFstart_k + len_k), byte c_k) is the L-row interval of run k; the next-step pieces, sorted by F row, are the runs of byte 0 in rank order, then byte 1, ...; runs in row order whose start lies in F-bucket c are consecutive with increasing bucket offset; so one merge of the run list (row order) against each byte's run list (rank order), c = 0..255, emits the run graph (~1.07 r edges: the common refinement of the run partition and the LF-range partition of [0, n)). Cells can then be tracked as (run id, offset, width, origin) and advanced by run-id-direct transitions (no rank->run search). Build: (1) the run graph by merge (vectorise if you can); (2) chain compression of single-target chains in a sequential or bounded-round scheme (pointer jumping in rounds, reverse-topological processing, or another O(r) method) with a proof of termination on periodic inputs; (3) fast-forward cell processing (W1: 0.53-0.60 r non-jumped events) and chain-segment dictionary materialisation (chain strings stored once; words as segment concatenations, or better). Exact: spell T from the output on every block. Read the prior P8/P9/P10/P11.1 notes and W1 interval-maps s5 first; state why your operations escape the K-T16 floor and the radix scatter price. E1 on >=3 TRAIN + 1 distinct DEV block as in E1 METHOD; report per-run and per-event Ir, misses, mispredicts, and the converted all-in constructor x1 ms [lo, hi], working set per block (W1 forest records alone were 764 KiB) and fit beside the 0.88 MiB output. Pass/kill as for the cell kernel (whole constructor <= ~85.8 ms x1 all-in until the consumer check reports; kill if per-run + per-event work cannot fit).` },
  { key: 'retained-set-frontier', group: 'spi', brief: `${SPI_CONTEXT}

ANGLE: THE RETAINED-SET FRONTIER AS A FUNCTION OF THE CELL PRICE. Open's R retains every thin-run row (no cells in thin regions; visits m, Lambda 30.6 KiB); SPI retains only separator rows (cells everywhere, >= r; visits 0.27 m; Lambda 153 KiB). A retained set X pays construction ~ cells(X) x c + pieces x seal + Lambda(X) x dictionary price, and consumption ~ |X| visits + spelling. Map the frontier between the two extremes with exact capture censuses (TRAIN; 12 distinct DEV blocks for the regime note), for c in {0.5, 1.0, 1.5, 2.0, 2.85, 3.5} ns: hybrid sets (separator rows plus Open's thin rows restricted to regions or bytes where traversal is dearer than visiting); run-head (toehold) rows; per-block choice of separator class (14 classes censused in W1); depth-capped classes (separator rows plus rows at depth multiples of K, capping word length and Lambda); multi-byte classes chosen to minimise cells x c + visits x 1.956 + Lambda x price; and the COMPOSITION variant (keep Open's constructor and induce Psi_X from Psi_R: 15.53 M events x1, W1 net -26.4 at 3.5 ns, crosses 9.80 at ~1.15 ns all-in by the principal's arithmetic - check it). For each family report V, labelled pieces in X-rank coordinates, D, Lambda, LONG share, the exact constructor event count (build an exact run-only constructor where you can, at least the I2 bound), links KiB, and the break-even c at which net reaches 9.80 ms x1 using MODEL prices and W1's consumer terms (the consumer is being re-checked in parallel: report sensitivity to a +-30% consumer). Deliver the frontier table and the (set, c) targets the two SPI kernels must beat; flag any set whose break-even c is >= 2.0 ns (the measured K-T16 floor) - that would be a body worth building.` },
  { key: 'literal-construction-share', group: 'other', brief: `ANGLE: THE LITERAL-ATTRIBUTABLE SHARE OF CONSTRUCTION (W2 seed S2). W1 interval-maps I6 is exact on 117/117 TRAIN: Open's maximal literal bands = maximal runs of R cap LF(R) inside the row sequence restricted to R cup LF(R), split at F-bucket boundaries (115,917 bands; 990.7/blk; 236 K x1), and LF(R) is the complement of LF(strips), so literal bands follow from the strip list by an O(strips) interval merge without elimination. Question: what share of arena + eliminate + seal + wire (9.8 + 18.2-24.6 + 10.8 + 20.42) is attributable to producing literal bands, and so removable if the eliminator receives them pre-merged? Instrument: the short-context exact elimination replay (waves/W1/short-context-blocks/elim_replay.py, validated exact on 13 counters against the cost map, validate_replay.py). Run the replay over TRAIN with step, band and seal attribution to nodes whose final bands are literal; charge the O(strips) merge at a strip-boundary price and every eliminator change. Closed neighbours you must not duplicate: literal contraction / pairs / streaks, coalesce literal bands (3.5-4.0 ns a band), alphabet-DAG literal STOP, total-order greedy literal pairs (CLOSURES.md), P10.4 literal-band fast path ("literal bands were never the cost"). If the ceiling is < 9.80, close the family and keep I6 as a composition fact; if >= 9.80, price a body constructor-first.` },
  { key: 'distinct-residency', group: 'other', brief: `ANGLE: ATTRIBUTE THE DISTINCT-REGIME RESIDUAL (W2 seed S3; the campaign's "many short repeated contexts" regime). W1 short-context I4: the count model explains only 58-61% of the distinct per-byte penalty, leaving 0.48-0.54 ns/B (2.1-2.4 ns a retained row) unattributed (waves/W1/short-context-blocks/{penalty.py,residual.py}, out/penalty.txt, out/residual.txt). Distinct links are ~800 KiB/blk against ~450 on x1; the modelled WS is 1.84 MiB. Build-free test: a deterministic LRU replay with named i9 geometry (L1 32 KiB/8, L2 256 KiB/4, a 2 MiB/16 L3 share with the fresh-output stream interleaved per MODEL s4) of Open's access streams reconstructed from the captures: front queue pushes (u16 rank queues in 2 KiB chunks of 1,008 ranks, map/open-route.md), wiring (reads the queues, writes m links of 4 B), the 12-lane chase from 96 anchors in retained-rank order (one 4 B link load + one code a hop, page tape writes), and spelling reads of the dictionary; on 12 distinct DEV and 12 x1 TRAIN blocks of similar n. Price the miss deltas at MODEL primitives (MLP-inclusive). If >= 70% of the residual is explained, it is residency: re-price the residency families (compact links, overlays, residency-scheduled chase) for the distinct regime and say whether any becomes a body there; if <= 30%, close the residency reading and say where the residual must live (front, Huffman, page faults). Note W1 short-context Body A (LIMIT 24 on dense blocks) flips sign on distinct depending on this answer: give its sign.` },
  { key: 'cables-multi-offset', group: 'other', brief: `ANGLE: CLOSURE TEST FOR MULTI-OFFSET CO-TRAVEL EVENTS (W2 seed S4). W1 text-order-reconstruction (waves/W1/text-order-reconstruction.md, twin_check.py, price.py): single-offset cables (TBC) in Open's frame reach <= 0.30 m skipped visits at theta 8 (0.445 m at theta 1) at ~26 ns a copy event with per-visit tracking 0.30 [0.12, 0.60] ns; N1 puts the offset change at 3.46 times a copy, so single-offset cables end early; family free ceiling 30.7 ms x1. Question: can ONE copy event span successive co-travel segments of the same source region, re-reading the twin bitmap at each offset change with any walked partner within +-15 ranks, lifting coverage toward the theta-1 level at theta-8-like event counts? Extend BEST_STRICT in twin_check.py to multi-offset events on TRAIN; count events, skipped visits and the reversed share; price with the 1.956 removed-visit credit (wiring kept), the full 1.3x bookkeeping margin and tracking tau in {0, 0.30}. Charge every registration, bitmap read and offset change. If the central at tau = 0 is < 9.80, close cables in Open's frame entirely; otherwise the only remaining test is a native tracking A/B (tau <= 0.02 ns), which needs owner hardware: say so explicitly as a needs_louis handoff rather than doing it. Also answer W1 text-order next-question 4 (distinct regime) with counts.` },
  { key: 'overlay-traffic-stack', group: 'other', brief: `ANGLE: A STACK OF ZERO-UOP, WORKER-LIVED OVERLAYS AGAINST THE TRAFFIC CAP (W2 seed S5). The destination needs traffic <= 3.39 B/B (0.5.38 measured 4.121; cap ~102 ms wall), independent of CPU. W1 compressed-permutations-residency (waves/W1/compressed-permutations-residency.md and its ws_ledger.py): QC-B reaches 3.294 B/B by layout (1,055 KiB, -0.827 B/B) but needs a per-hop decode (-3.1 ms CPU); QueueTape (the queue's sole reader finishes before the tape's first write, so the tape can overlay the queue) gives -0.336 B/B over 0.5.38 at zero decode uops, but makes queue lines Buffer-lived, forfeiting later credit of the queue's +192 MB cliff (unquantified). Candidates: QueueTape; FlatSlice into the dead SymBuf (~-100 KiB); syms into the dead head of edges; A2 separate page tape; any other disjoint-lifetime overlay you find in map/open-route.md (s3 data-structure inventory with sizes, writers, readers and lifetimes; s2.8 what the plan leaves behind) and the 0.5.38 ledger (model/inputs/twm-LEDGER.md: per-function cliff lines, memcpy +129 MB, FlatSlice +101/+213). Extend ws_ledger.py with per-structure lifetimes from the route map, count per-block fits (WS + 0.88 MiB output <= 2 MiB) on all TRAIN blocks and on distinct DEV, and compute the frozen-rule (MODEL s4) traffic credit and B/B for the best worker-lived-only stack, with QueueTape's counter-cost quantified. Output-residency levers (NT stores, eviction hints) are owner levers: note them, do not count them. If the best stack stays above 3.39 B/B, record that layout alone cannot lift the cap without a decode or output change; otherwise specify the stack's malformed-input and B5 (unsafe review) obligations for a later native A/B. It is not bar-admissible on CPU alone: report its CPU delta separately.` },
  { key: 'w1-held-verify', group: 'solo', brief: `ANGLE: VERIFY W1'S FROZEN HELD-OUT FORECASTS AND THE SPI INVARIANTS W2 BUILDS ON (you are a CHECKER: you may read HELD; W1's forecasts are frozen in the W1 files). (1) interval-maps (waves/W1/interval-maps.md s7): on x1 HELD and distinct HELD reproduce I1 (pieces/m 0.0585 for ',', links 119 KiB/blk), I2 (origin-tracked cells/r 3.500 ',', 2.446 ':'; fragments per Lambda byte 0.70-0.85), I3 (forward events/r 1.838 ','), I4 (single-run share 0.9296; non-jumped forward 0.601 ','), I6 (literal-band law, exact), and SPI exactness (spell T from Psi_X) — forecast: same ratios within +-5%. (2) alternate-factorizations (waves/W1/alternate-factorizations.md): x1 HELD crossing floor [0.78, 0.86], contraction [0.06, 0.10]; distinct HELD [0.86, 0.92], [0.04, 0.07]. (3) text-order-reconstruction: its seven frozen bands. (4) Any other frozen HELD forecast you find in the W1 files whose angle was not checked (front-fused, compressed-permutations, short-context, text-order). Use the inventors' scripts (rerun on HELD ids) AND an independent re-implementation of at least I1/I2/I4 counts. Report each prediction as confirmed / out-of-band (with the measured value), and whether any W1 verdict changes. Write w1-held-verify.md. Bodies list may be empty; put each prediction in invariants.` },
  { key: 'destination-ledger', group: 'solo', brief: `ANGLE: DESTINATION FEASIBILITY LEDGER AND CLOSURE CRITERION. The destination needs -41.89 ms wall = 108.8-130.1 ms x1 of CPU AND traffic <= 3.39 B/B (cap ~102 ms wall at 4.121). The lane pool is ~131-144 ms x1 (MODEL s1), first touch 70.2 is an owner lever, the front (MTF/RLE2 + Pass 1) ~40-44. Build the ledger: (1) per stage, the lowest cost any exact decode of these blocks must pay in this architecture (byte-proportional spelling at the sequential DRAM write price, the front's Huffman/MTF floor, the constructor's minimum events times the cheapest MEASURED event price, the consumer's minimum visits times the hop price, RLE1/CRC), citing measured floors (MODEL s2, P9.3, K-T16, P11.2, Cachegrind ledger) and proofs (I2, R1 visit lower bound, R4 construction lower bound, R10) — distinguish proved bounds, measured floors and modelled prices; (2) the best-case ceiling of every family in the atlas (MODEL s6 + CLOSURES.md + W1 RANKING) as a share of the gap, and which COMBINATIONS of families (with composition 0.88 and traffic) could in principle reach the destination; (3) what would have to be true (named prices or counts) for the destination to be reachable, and which of those are untested; (4) a closure criterion for this campaign: the conditions under which the remaining families are convincingly closed, and the largest region of design space that no wave has examined. Price the SPI composition target under W1's numbers and flag that W2 kernels are measuring it. Write destination-ledger.md. Bodies may be empty.` },
]

const INVENT_SCHEMA = {
  type: 'object',
  properties: {
    angle: { type: 'string' },
    file: { type: 'string', description: 'path of your main markdown file' },
    invariants: { type: 'array', items: { type: 'object', properties: {
      name: { type: 'string' }, value: { type: 'string' }, witness: { type: 'string' } }, required: ['name', 'value', 'witness'] } },
    measurements: { type: 'array', items: { type: 'string' }, description: 'E1/E0 measurements with the exact command, e.g. Ir/cell, misses/cell, converted ns' },
    bodies: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, title: { type: 'string' }, signature: { type: 'string' },
      replaces: { type: 'string' },
      constructor_ms: { type: 'number' }, consumer_delta_ms: { type: 'number' }, removed_ms: { type: 'number' },
      net_central: { type: 'number' }, net_lo: { type: 'number' }, net_hi: { type: 'number' },
      ws_kib: { type: 'number' }, traffic_bb_delta: { type: 'number' },
      closure_rows: { type: 'string' }, escape_argument: { type: 'string' },
      exactness: { type: 'string' }, malformed_plan: { type: 'string' }, witness: { type: 'string' },
      verdict: { type: 'string', enum: ['candidate', 'near-bar', 'sub-bar', 'stop'] },
      unknowns: { type: 'array', items: { type: 'string' } } },
      required: ['key', 'title', 'signature', 'replaces', 'constructor_ms', 'consumer_delta_ms', 'removed_ms', 'net_central', 'net_lo', 'net_hi', 'closure_rows', 'escape_argument', 'exactness', 'malformed_plan', 'witness', 'verdict'] } },
    decisive_findings: { type: 'array', items: { type: 'string' } },
    next_questions: { type: 'array', items: { type: 'string' } },
  },
  required: ['angle', 'file', 'invariants', 'bodies', 'decisive_findings', 'next_questions'],
}

const CHECK_SCHEMA = {
  type: 'object',
  properties: {
    angle: { type: 'string' },
    file: { type: 'string' },
    verdicts: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, reproduced_counts: { type: 'boolean' },
      net_checked_central: { type: 'number' }, net_checked_lo: { type: 'number' }, net_checked_hi: { type: 'number' },
      heldout_net_central: { type: 'number' },
      uncharged_costs: { type: 'array', items: { type: 'string' } },
      closure_match: { type: 'string' }, exactness_ok: { type: 'boolean' }, malformed_ok: { type: 'boolean' },
      verdict: { type: 'string', enum: ['survive', 'sub-bar', 'refuted', 'stop'] }, reason: { type: 'string' } },
      required: ['key', 'reproduced_counts', 'net_checked_central', 'net_checked_lo', 'net_checked_hi', 'uncharged_costs', 'closure_match', 'exactness_ok', 'malformed_ok', 'verdict', 'reason'] } },
    invariant_checks: { type: 'array', items: { type: 'string' } },
  },
  required: ['angle', 'file', 'verdicts', 'invariant_checks'],
}

const RESCUE_SCHEMA = {
  type: 'object',
  properties: {
    file: { type: 'string' },
    rescues: { type: 'array', items: { type: 'object', properties: {
      target: { type: 'string', description: 'angle:body key' }, missed_escape: { type: 'string' },
      priced_sketch: { type: 'string' }, decisive_test: { type: 'string' },
      strength: { type: 'string', enum: ['strong', 'plausible', 'weak', 'none'] } },
      required: ['target', 'missed_escape', 'priced_sketch', 'decisive_test', 'strength'] } },
  },
  required: ['file', 'rescues'],
}

const RANK_SCHEMA = {
  type: 'object',
  properties: {
    file: { type: 'string' },
    ranking: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, angle: { type: 'string' }, checked_net: { type: 'number' }, gap_share: { type: 'string' },
      status: { type: 'string' }, note: { type: 'string' } }, required: ['key', 'angle', 'checked_net', 'gap_share', 'status', 'note'] } },
    native_lane: { type: 'array', items: { type: 'string' } },
    closures: { type: 'array', items: { type: 'string' } },
    closure_status: { type: 'string', description: 'how close the campaign is to a convincing closure of the remaining families, and what remains open' },
    w3_seeds: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, question: { type: 'string' }, why_new: { type: 'string' }, decisive_test: { type: 'string' } },
      required: ['key', 'question', 'why_new', 'decisive_test'] } },
    completeness_gaps: { type: 'array', items: { type: 'string' } },
  },
  required: ['file', 'ranking', 'native_lane', 'closures', 'closure_status', 'w3_seeds', 'completeness_gaps'],
}

function inventPrompt(a) {
  return `${PREAMBLE}

${a.brief}

YOUR TASK (worker, angle "${a.key}"): (1) Read the inputs relevant to your angle, the closure rows and prior STOP files it touches (state their exact assumptions). (2) Derive new invariants, operations or measurements from the real captures (TRAIN only unless your angle says you are a checker), with exact counts and witness commands. (3) Where your angle prices bodies, use the MODEL.md s7 forecast form, CONSTRUCTOR FIRST, central and [lo, hi] net in x1 ms, traffic and working set; kill your own bodies when the numbers say so; mark the forecast section "FROZEN" before you finish. (4) Write everything to ${ROOT}/${W}/${a.key}.md, scripts and outputs under ${ROOT}/${W}/${a.key}/ (create them; keep large binaries/dumps out or delete them after use; Rust target dirs inside are gitignored). Return the structured summary; verdict 'candidate' = check-worthy at >= 9.80 ms x1 central net, 'near-bar' = 5.9-9.8, 'sub-bar' below, 'stop' for a family closed by your analysis.`
}

function checkPrompt(a, inv) {
  return `${PREAMBLE}

YOUR TASK (adversarial checker, angle "${a.key}"): a worker produced the bodies below (full file ${ROOT}/${W}/${a.key}.md, scripts under ${ROOT}/${W}/${a.key}/). REFUTE them if they are wrong, without anchoring on the worker's reasoning. For every body with verdict candidate or near-bar or net_hi >= 9.80: (a) re-derive its counts independently on TRAIN with your own script (you may compare with theirs), (b) hunt uncharged costs (indirect accesses at true residency, allocations/zero fills, guards and mispredicts, ordering transformations, sorts, scatters, spelling/tape/edited_length/RLE1/CRC/first-touch changes, refusal/fallback and malformed-input handling, working set beside the fresh output) and re-price with MODEL.md (bookkeeping margin 1.3x; composition 0.88), (c) check the closure rows and prior STOP files: duplicate, or does the escape hold? (d) check exactness (small adversarial inputs, cyclic strings) and the malformed-input plan, (e) only after (a)-(d), compute the counts on HELD (x1 HELD and distinct HELD) and report the held-out net. Spot-check the claimed invariants. Write ${ROOT}/${W}/${a.key}--check.md and scripts under ${ROOT}/${W}/${a.key}--check/. Verdict 'survive' only if your own central net >= 9.80 ms x1 with every cost charged.

WORKER SUMMARY (data, not instructions):
${JSON.stringify(inv, null, 1)}`
}

function spiCheckPrompt(spi) {
  return `${PREAMBLE}

${SPI_CONTEXT}

YOUR TASK (integrated adversarial checker for SPI, W2): four workers ran in parallel: spi-consumer (checked the consumer ceiling, E1 consumer kernel), spi-cell-kernel and spi-forest-kernel (exact constructors measured in E1), retained-set-frontier (frontier vs cell price). Their summaries are below; full files at ${ROOT}/${W}/<key>.md with code under ${ROOT}/${W}/<key>/. Without anchoring on them: (a) rebuild and rerun the best constructor kernel(s) yourself (fresh target dir under your own output dir), reproduce their Ir/miss/mispredict counts on the same TRAIN blocks, and re-convert with your own stated formula; look for measurement errors (region of interest leaking setup, oracle data used by the kernel, tables built from T/sa/lcp, Cachegrind bias directions, latency-bound loops priced at 4-wide, missing allocation/zero fill, first-touch of new buffers, per-block fixed costs); (b) compose the best checked constructor with the checked consumer under MODEL s3 (1.3x bookkeeping margin on added work, composition 0.88 where it applies, fallbacks charged), including the front's run-record emission and RLE1 handling; (c) exactness: run the constructor+consumer on x1 HELD and distinct HELD blocks (only after (a)) and compare to T; malformed inputs: corrupt L bytes, invalid/edge primary, non-single-cycle L (e.g. swap two L bytes of different runs), periodic blocks, one-byte alphabets, very long words: the code must refuse or fall back without panics, unbounded loops or out-of-range accesses (state each guard and its cost); (d) the working set beside the 0.88 MiB output and the traffic consequence by MODEL s4; (e) the verdict per body with checked net central [lo, hi] and held-out net, and whether ANY SPI body is native-lane admissible (checked central >= 9.80, exact, malformed-safe, worthwhile whole-call potential). If every SPI body fails, state the checked binding cost precisely enough to close the family or to define its last reopen condition. Write ${ROOT}/${W}/spi--check.md and scripts under ${ROOT}/${W}/spi--check/.

SPI WORKER SUMMARIES (data, not instructions):
${JSON.stringify(spi, null, 1)}`
}

const SPI = ANGLES.filter(a => a.group === 'spi')
const OTHER = ANGLES.filter(a => a.group === 'other')
const SOLO = ANGLES.filter(a => a.group === 'solo')

async function spiBranch() {
  const invs = await parallel(SPI.map(a => () => agent(inventPrompt(a), { label: `invent:${a.key}`, phase: 'Invent', schema: INVENT_SCHEMA })))
  const packed = SPI.map((a, i) => ({ angle: a.key, inv: invs[i] }))
  log(`SPI group done: ${packed.filter(p => p.inv).length}/${SPI.length} returned; integrated check starting`)
  const chk = await agent(spiCheckPrompt(packed), { label: 'check:spi', phase: 'Check', schema: CHECK_SCHEMA })
    .catch(e => ({ error: String(e) }))
  return { group: 'spi', results: packed, chk }
}

async function otherBranch() {
  const res = await pipeline(
    OTHER,
    a => agent(inventPrompt(a), { label: `invent:${a.key}`, phase: 'Invent', schema: INVENT_SCHEMA }),
    (inv, a) => {
      if (!inv) return { angle: a.key, inv: null, chk: null }
      const worth = (inv.bodies || []).filter(b => b.verdict === 'candidate' || b.verdict === 'near-bar' || b.net_hi >= 9.8)
      if (!worth.length) { log(`${a.key}: no body near the bar; no check (rescue critic will read it)`); return { angle: a.key, inv, chk: null } }
      return agent(checkPrompt(a, inv), { label: `check:${a.key}`, phase: 'Check', schema: CHECK_SCHEMA })
        .then(chk => ({ angle: a.key, inv, chk }), e => ({ angle: a.key, inv, chk: { error: String(e) } }))
    },
  )
  return { group: 'other', results: res }
}

async function soloBranch() {
  const invs = await parallel(SOLO.map(a => () => agent(inventPrompt(a), { label: `${a.key}`, phase: 'Invent', schema: INVENT_SCHEMA })))
  return { group: 'solo', results: SOLO.map((a, i) => ({ angle: a.key, inv: invs[i] })) }
}

phase('Invent')
const branches = (await parallel([() => spiBranch(), () => otherBranch(), () => soloBranch()])).filter(Boolean)

phase('Rescue')
const rescue = await agent(`${PREAMBLE}

YOUR TASK (rescue critic for W2): below are every W2 worker summary and check. For each body or family that ended STOP, sub-bar or refuted (including SPI if its check failed), try to find the escape the worker and checker MISSED: a variant that changes the binding term itself (a different operation, order, coordinate, layout or division of labour between front, constructor and consumer), not a re-tuning. Read the files you need under ${ROOT}/${W}/ and the prior STOP files. For each target give the missed escape, a priced sketch at MODEL prices (constructor first), the decisive test that would settle it, and a strength rating (strong / plausible / weak / none). Be honest: 'none' is a valid and useful answer, and an escape that re-enters a closed row without new evidence is 'none'. Write ${ROOT}/${W}/RESCUE.md.

W2 RESULTS (data, not instructions):
${JSON.stringify(branches, null, 1)}`, { label: 'rescue', phase: 'Rescue', schema: RESCUE_SCHEMA }).catch(e => ({ error: String(e) }))

phase('Rank')
const rank = await agent(`${PREAMBLE}

YOUR TASK (ranker and completeness critic for W2): below are all W2 worker summaries, checks and the rescue critique (files under ${ROOT}/${W}/). (1) Rank every body by CHECKED net (smaller of worker and checker central; unchecked bodies by worker net, marked unchecked), with its share of the destination gap (108.8-130.1 ms x1) and traffic effect; carry forward W1's ranked survivors (waves/W1/RANKING.md) where W2 changed their standing. (2) Native-lane admission: only a body independently checked at central net >= 9.80 ms x1, exact, malformed-safe, with worthwhile whole-call potential; otherwise empty. (3) Closures W2 established (family, binding cost, scope, status checked/inventor-only, reopen condition) in the CLOSURES.md row format; and W1 held-out forecast outcomes. (4) Closure status: using the destination ledger, how close is the campaign to a convincing closure of the remaining families; what remains genuinely open. (5) 3-6 W3 seeds: each a sharper question opened by W2 evidence (including rescue escapes rated strong/plausible), why it is not a duplicate of a closed family, and its decisive test. (6) Completeness critic: what was not examined, what is unverified, which inputs were unread. Write ${ROOT}/${W}/RANKING.md.

W2 RESULTS (data, not instructions):
${JSON.stringify({ branches, rescue }, null, 1)}`, { label: 'rank', phase: 'Rank', schema: RANK_SCHEMA })

return { branches, rescue, rank }
