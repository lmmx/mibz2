# Map part "stops": ledger of tested premises for fundamentally different inversion routes
Compiled 24 Dec 2026, build-free; nothing re-measured. Numbers are quoted from the pinned records and checked against them by
`map/stops-ledger/verify_pins.py` with `checks_*.py` (replay: `python3 verify_pins.py checks_de.py`). "Gate" = that record's frozen rule. A premise
below reopens only under the changed premise its record names (quoted as **Reopen**).

**Pins.** Master 9792490c. `DE:n` = frontier/dead-ends.tsv line n (the BRIEF's "#n", n < 300). `RS:n` =
docs/journal/2026-12-08-routing-and-spelling/README.md. `RP:n` = docs/journal/2026-12-21-representation-programme.md. `RC:n` =
docs/journal/2026-11-24-algorithm-level/rauzy-census/results/README.md. `LY:n` = docs/journal/monodromy/2026-11-10-lyndon-literature.md. `AT:` =
frontier/atlas/. Branches (read with `git show REF:PATH`): `LTA:n` = 89483dc7 (origin/research/lf-text-anchors, PR #4007)
research/composition-probes/lf-text-anchors/README.md (THEORY.md, LOG.md alongside); `RTF` = 6e942815 (origin/explore/run-text-fold, PR #4020)
research/composition-probes/run-text-fold/{README,METHODS,LOG}.md; `PGD:n` = edda8f27 (origin/claude/project-thread-jgmied, PR #4024)
research/composition-probes/prefix-group-decoder/README.md; `SOH:n` = e7c6cb45 (origin/claude/exciting-shannon-0vsbqx)
research/explorations/synth-operation-holes/README.md; `RD:n` = ecaa416b docs/journal/2026-12-22-reimagined-decoder.md (PR #3872; fetch the object by
SHA). Corpus x1 = 233 Open Wikidata blocks: n 209,697,662, r 15,141,602, m 26,567,581.

## 0. Cross-cutting facts that bound every family
- **Leap bar (empirical; RS:4842-4856).** Open makes 1.64-1.93 dependent events (elimination steps + visits) per L-run for LIMIT 0..16; each step
  saved by a larger LIMIT costs ~7 visits. Adopted bar (T122): a decoder earns a full ledger only below 1 dependent event per L-run. Only paired
  returns (0.16 outer visits per run) went below, at 32x Open's build Ir (section H). It is not a theorem.
- **Open's operation economy (PGD:106-118).** Open's constructor counts 16.3M records + 2.67M steps + 0.83M bands + 26.6M wired rows at ~2 ns each
  (VM). The best rival (prefix groups) needed ~133M elementary ops, so 0.7-0.9 ns each. A rival doing 3x the counted ops must be 2.5x more efficient
  per op. Counting steps without pricing mispredictions mis-ranked the nested-strip body (SOH:58-61).
- **Visit-cutting objects are plentiful; acquiring them is what fails.** Measured cuts: minimum prefix groups 17,633,145 visits (-34%); alphabet-DAG
  -45.18% of m; prebuilt pi_open -35.7%; twins leave 0.760 of link reads; tau=1 kept set 5.30M visits; LZ77 42.5 B/phrase vs 7.89 B/visit, worth 96.2
  ms net as a free oracle on 10t_direct (SOH:94-100). Every paid constructor exceeded its saving (sections C-H).
- **Per-byte (n-hop) navigation loses even with free construction (RP:240, 291, 336-356;
  research/composition-probes/decoder-algebra/README.md:274-298).** The i9 10t allowance is 0.59874 core-ns/step. Best layout M (Nishimoto-Tabei move
  directory) costs 0.7360 ns/B, giving 95.40 ms decode vs 83.88 target. Its break-even is 0.3661 ns per charged lookup, against the fastest measured
  scalar chase of 0.4500 ns on a smaller hot table. Affine LF/Psi cost 1.742/1.730 ns/B; wavelet 4.279; dense Psi 6.459. Phrases-first: n hops >=
  1,116 ms CPU = 116 ms wall at 1.33 ns, ~390 ms at 4.45 ns (RD:51). Destination-first run-space tour needs < 0.38 ns/hop, below the 0.51 port floor
  (DE:241).
- **Output floors.** Fresh 838.8 MB x4 needs ~52 ms wall of stores at 16.14 GB/s on 10 threads, plus ~8.4 ms wall of first-touch faults (RD:31). A
  correct decoder must touch 733,009/740,934 input lines; compulsory I/O is 14.541 active CPU ms x4 (research/explorations/decoder-floor/README.md:7).
  Campaign budgets: BRIEF section 3.
- **Distinct data doubles m/n**: dump start 23.48% vs 12.67%, mean word 4.26 vs 7.89 B, and every per-visit cost scales with it (RD:63-70).
  Prefix-group cost rose 0.786 -> 0.877 ns/row on the December windows (RTF README:19-23).
- **Lower bounds exist only in stated models.** One marked query from raw run records = Theta(r) cell probes (de Bruijn witness; word-RAM open at
  unbounded n/r; RS:2976-2985). One selected Phi shift or jump row = Omega(r) raw-record probes; Fibonacci rotations defeat constant-per-piece bounds
  (RS:4274-4296). Monotone-clock cut-and-seed builders: a DP over all tilings (LTA THEORY.md:391) gives 1.527 regular / 0.806 flexible at H=32, 4.45
  ns, against 0.9192 allowed (LTA:262-275).

## A. Induction / elimination orders and iterations
- **Rauzy induction order census** STOP (DE:4, DE:7; RC:13-24, 150-168). Ten orders were run on Open's auxiliary IET. Steps: right end 2,668,970 at
  24.6 ns/step; best order monodromy_1279 2,223,511 (-16.69%); proved floor r2_E 1,831,217 (-31.39%). Free-first orders cost 831 ns/step online
  (online_flat 159.6) against a break-even of +4.9 ns/step. The ceiling is 1.41% of 1-worker wall (2.65% at the floor). The band count, 827,858, is
  invariant over all orders, so wiring and emission are unchanged. Left 1.110x, two-sided 1.014-1.075x, Zorich 1.075x (3 spirals in 233 blocks, 1.62
  sub-steps per streak). On the full r-run exchange: right end 1.812r vs 1.279r (floor 1.220r). Non-step A6b work is 48.9%. The surface_dynamics port
  was KILLED. **Reopen:** an order costing <= +4.9 ns/step.
- **Lyndon / Schutzenberger-Melancon theory** (LY:19-55; tests in docs/journal/monodromy/2026-11-10-lyndon-literature/lyndon_induction_tests.out.txt).
  Theorem 5: under every order of right-handed steps, the steps are the inner nodes of the tree above a hinge. An order that keeps the Lyndon tree
  cannot beat the right end; the 1.279r order changes the grammar. Induction inverts the extended/bijective BWT; no paper inverts from run-length form
  in fewer than n LF steps or in time depending on r alone. Two-run columns are Euclid by subtraction. Verdict: "For the decoder's speed: nothing."
- **Round/parallel structure of induction (theory).** Largest-first needs Omega(sqrt n) rounds (RS:1830). ZERO-PAYMENT is P-complete; Zorich phases
  are O(d log n) (RS:2089); a 40-symbol byte alphabet keeps P-completeness (RS:2254). On Wikidata, band-neutral recompression rounds are linear in r:
  median R 2,837, R/r 0.022-0.079, floor 1.2203r vs Rauzy 1.8122r (frontier/deltas/2026-12-08-explore--atom-type-census.md). Regular cuts:
  research/composition-probes/regular-points-reduction/findings.tsv:2.
- **Recompression round as an acquisition kernel** STOP (DE:178). The observable-attached round costs 182.3 cycles per live band-round over sum d =
  6.96r: K/B 41.3 against a break-even of 4.4 cycles. Image order plus overlay alone cost 55; an ideal 10-way split gives 4.1x. The c>=1 rule has
  median 1,785 rounds and sum d 151r. Recompression as *grammar construction* is outside its scope.
- **LIMIT / kept-set sweeps** STOP (DE:14, DE:78; research/synthesis/open-residual-run-floor/findings.tsv:3-5). LIMIT 16 is the knee. Moving tau 16 ->
  8 -> 1 cuts visits 13.53M -> 10.21M -> 5.30M, but thick strips grow 1.75x -> 5.81x and bundles 1.44x -> 4.98x. Even a zero-cost per-block LIMIT
  oracle stays under the 3% gate. Open1(32) beats Open1(16) by 1.7-5.4% (DE:104), which is an Open tweak, not a new route.
- **Residual elimination: LIMIT 1 -> 0, and closed Open** STOP (DE:147; RS:4842-4848). 13.03M added steps remove 10.85M codes. C+E rises +361 ms
  (+59%), construction costing 8.26x the walk saved: break-even step 9.1 ns vs 36.7 measured. LIMIT 0 runs at 3.54x production. Closed Open costs 71
  Ir/step over 27.44M steps; elimination alone, 1,952M Ir, exceeds shipped induction+wiring+walk, 1,543M.
- **Interval-first elimination order** STOP (DE:152). Open's word for d ends with L[next(d)], so a one-code affine piece maps onto one L byte. The
  5.30M residual rows form 5.15M same-byte stretches, at most 1.031 rows per piece against a bar of 6.1. "Open: none by reordering."
- **Cheaper per-row elimination (splice contraction)** STOP (DE:155): 7.20 ns/row vs chase-4 5.10 at m = 116,600, never below chase-4 at 16K-1M rows.
  **Step micro-reshaping** STOP (DE:192, DE:237): Zorich 1.273x; the step is bound by its dependent link chain; registers gain 0.9928/0.9960.
- **Iterated contraction Open^2/Open^d, OneHop** STOP (DE:104). Cross-strip coalescence is <= 0.50% of m1. Unique words grow 1.42-1.89x and spelling
  1.63-3.10x. About 83% of level-2 thick rows target another thick row, capping OneHop at 7.9-9.7% of m1. Even at C_2 = 0 the walk does not beat
  Open^1; paid C+E is 2.58-3.34x. **Reopen:** Pass-1 fusion with L1=24..32, or flat-span consumers.
- **Anytime / selective bucket-width induction** STOP (AT:constructors/2026-12-02-anytime-endpoint-induction.md): visits -22.1% yet 1.57-1.68x slower;
  Pass-1 regret +15.48% vs a 5% bar. **Two-stack contact selector** STOP (DE:172): origin mass -41.6..-47.4% but construction 1.34-1.53x. **Birth
  interning** STOP (DE:164): 1.27-2.59x on the i9; 0.87x only in a 10-copy microbenchmark.
- **Gap-only contraction for selective Phi placement** (RS:4274-4296, 4359-4370). Deleting each run translation's first arrow and right-end inducing
  the interior costs 1.413r (0.102n) vs a ~0.8r budget. Exact batched contraction plus factored spelling costs 0.158n vs Open's 0.1427n. Outcome: use
  Phi as an accelerator of Open's walk, not a replacement.

## B. Powers, doubling, LF^k, time-spaced anchors
- **Labelled powers LF^k as interval maps** STOP (DE:25). Pieces of LF^k are the runs of the preceding-k-mer column: P_k/n is 0.064 (k=1) to 0.250
  (k=32). At visit parity (k >= 9) the table is ~5x Open's bytes (0/117 fit). On Open's T, P_k/m is 0.552-0.736 for k=1-8. Composition only adds
  pieces.
- **Doubling by independent gathers** STOP (DE:26): 4.9-5.8 ns/row per round (about one visit). Visits fall to 0.555/0.342/0.246x after 1/2/3 rounds,
  but C+E is 152.6-325.9 vs 66.5 ms. **Reopen:** a constructor "sublinear in m or fused into A6a/A6b" that yields shared words.
- **Packed pair walk / pair doubling** STOP (DE:135): bytes per visit 7.72 -> 13.3-14.1, but paid 1.76-4.57x. Oracle ceilings of 0.75-0.80 ns/row
  equal the bare gather floor (0.76-1.2). "A doubled map must come from construction, not a pass." **Piecewise pair composition in wiring** STOP
  (DE:145): 1.90/1.69 rows per piece vs a bar of 6.1; a doubled map "can only come from the elimination retaining longer words".
- **KKP LF2 table** STOP (DE:29): walk -15%, but build_lf2 is 3.9-4.2x, net +104.5..+121.4%. **In-place LF^k** over the 3.6 MB table: 1.45-1.63x
  (research/composition-probes/segmented-inplace-lfk/findings.tsv:4).
- **Move-structure squaring/doubling in run space** STOP
  (research/composition-probes/{move-band-squaring,move-doubling-band-walk,move-pointer-band-squaring}/findings.tsv). O(r) M_1 from runs is exact.
  Band ratios m8/r 1.979, m16/r 2.725, m32/r 3.877. Global squaring pays 6.02-6.43x (5.6x Ir, 44-110x LL misses). Doubling k halves steps but doubles
  ns/step. Balanced pointers (d=2, +26.3% bands) give E 347.9 ms at k=16, still 1.27-1.31x Open's whole paid C+E.
- **LF-text anchors by cyclic interval powers (PR #4007)** STOP. Mechanism (LTA:39-57): time-indexed IDs from D_t = union of LF^i(D), with K = |D_t|
  cuts found in K probes. It is exact, including periodic and non-closing marks; final pages are independent; only 11,747 of 6.55M words were
  inspected for the RLE1 edit plan (LTA:171). Counts: 0.35136 probes and 0.54704 rank ops per row (16-step); K/n 0.195 (16-step) and 0.276 (32-step,
  58,219,528 records with 3,616,590 used) (LTA:127-143). Fresh x4 VM paired ratios (LTA:76-85): paid 8-step 5.798; paid 32-step 10.737; supplied table
  with paid queries 1.937; supplied base+table with paid queries and final pages 1.769 (0/10). It wins only when the IDs are supplied too: 0.880, or
  0.775 with final pages paid. Allowance 0.5849 ns/row keeping spelling, 0.9192 replacing it (LTA:178-229). Free per-block oracle at a 4.45 ns probe
  saves <= 0.065%; at 1.33 ns, <= 17.790%, and fixed-16 counts 9.021% (LTA:286-294). Twelve alternatives A-L (LTA:210-230) include lazy subqueries (>=
  0.226 probes/row), adaptive jumps (0.83) and schedule reversal J (0.896 screen, 57.7 paid). **Reopen:** a time-position source returning several
  ordered IDs or a whole usable range per operation, as part of construction; jumping unseen gaps; several queries per record (LTA:316-317, 345-352).
- **Radix inline wire** STOP (DE:276; AT:constructors/2026-12-24-radix-inline-wire.md:4). 96-symbol pairs cut 26.53% of visits (7,117,170), but
  6.995-7.159x local constructor ratios cost +1.811 ns/row vs 0.489 allowed.
- **Run-gcd uniform quotient** STOP (DE:133): q = 1 on 453/453 blocks; 71.7% of Wikidata runs have length 1.

## C. Derived columns, derived BWT, move structures, routing
- **Derived column from bands** STOP (DE:114). v4d's 741,512 bands are exactly the derived column's runs. C+E is still 2.46-2.84x four-lane Open,
  because elimination (~70% of C) is shared. **Reopen:** L_D's runs without eliminating the n-m non-anchor rows.
- **Section-slice projection** STOP (DE:115): 16,322,911 pieces = 1.36x v4d steps vs <= 0.8x; 98.8% of trie nodes are unary; the MTF-readable slice
  decides 6.27% of L_D boundaries.
- **Irreducible-chain derived runs** STOP (DE:116). r_D(I)-1 = the number of L-run boundaries whose pair-LF chain enters I. The walk costs 0.532n
  (0.428n fused) vs 0.25n. 9.87% of chains carry 90.3% of the mass, and selection is "not decided by any window of radius < n-5".
- **Derived-column move structure** FAIL (DE:117): 1.273x/1.274x warm vs a 1.05x bar; fast-forward costs 47.7 per visit. At the image-aligned fixpoint
  a single-cycle return map forces width 1.
- **Depth-one routing (all-sigma Schur / alphabet halving)** STOP (DE:118): Wikidata output inflates to 26.57M runs (3.538x r); the best halving is
  1.240n. **Reopen:** a single-letter factored multi-context constructor (break-even at K*=2).
- **Composition along the context tree** STOP (DE:122, DE:123): 0.9818x at depth 8 (<= 0.90x), trie 0.7825x (<= 0.50x). Floor F = L-run pieces outside
  T = 0.9938 r(L) for any word-valid chain from L-run bands. Escapes named (AT:products/2026-12-06-derived-text-composition-acquisition.md via
  AT:catalog.json): first-level bands spanning L-runs, or runs from MTF/RLE2/Huffman structure.
- **Union-root acquisition** (AT:products/2026-12-07-union-root-acquisition.md): one root 0.3145n vs 1.597n separately, still 4.27x Open's edges.
- **Run-space wavefront for derived_select_rle_u8** STOP (DE:121, DE:128): 23.57M walked + 10.95M reused spelling steps. On the i9: 1.146x v4d, 1.379x
  baseline, 2.46-3.00x four-lane Open; factored version 2.08-2.53x. **Reopen:** words not spelled byte by byte (K >= 2), or avoiding ~24M spelling LF
  steps.
- **BWT-direct return boundaries / Weiner links** (AT:products/2026-12-06-bwt-direct-return-boundaries.md:74-82). Full BWT-direct CST costs
  0.561-1.063n (9.25x v4d). 86.33% of non-hit boundaries die at step 0. Width >= 2 pair squaring gives 28.07M (0.269n, 2.34x v4d) FAIL. F-band
  wavefront batching clears (1.77M batches) but leaves 13.56M pair moves + 23.59M spelling; that is DE:121's STOP. **Monochromatic composed jumps**
  stop at stage 2: 16.17M/16.78M charged ops (AT:constructors/2026-12-06-monochromatic-composed-jumps.md).
- **Online top-3-gram constructors**: Rule B C+E 1.56-1.65x (AT:constructors/2026-12-02-top3gram-v5-multisentinel-induction.md). Prebuilt witnesses
  win only with free builds: f1b consumer 27.95 vs 80.21 ms with an 11,280 ms offline build; flat-c32 21.104 vs 94.542 ms with 1,968.85 ms
  (AT:catalog.json). Dense corpora (DE:120): 0/34 blocks pass even with in-tree oracles.
- **Cross-block word reuse** STOP (DE:132): 0.0254 of dictionary bytes vs control 0.0286; 80.1% of bytes are single-use words.

## D. r-index / Phi / SA samples / certificates
- **Long-chain global certificate** FAIL (DE:119). Chains are the r-index Phi-phrases, and the certificate is the run-boundary SA samples at 1.68r
  (0.121n). Total 0.276n vs 0.25n; a free certificate still costs 0.155n > OpenCells 0.130n; RLE2-shape certificates keep 99% of hits only with 71.9%
  of boundaries.
- **Phi-certificate run budget** STOP (DE:134): the budget per run-start sample is c* = 0.424 (-0.058..0.759 per block); 0/116 blocks admit one op per
  sample; known sources pay 1.68-1.87; OpenCells makes 1.71-1.98 visits per L-run. **Reopen:** a source under 0.42 per sample that also pays the
  uncharged terms.
- **Phi-copy route** STOP (DE:141): D = 0.159n vs 0.130n; the floor is r literal LF steps = 0.072n. **Phi-chain locality** STOP (DE:142): kappa_O =
  0.637; >= 0.131n. Spelling identity: AT:products/2026-12-07-phi-copy-spelling.md.
- **Phi-phrase anatomy (SA oracle; RS:4189-4200).** Median length is 1. Phrases of >= 16 B are 8.3% of r and carry 90.0% of n; >= 64 B, 4.2% carry
  80.0%; >= 256 B, 1.6% carry 56.4%. SA-order dependency depth is 4,233. One-way k=1 parse: 78.6% coverage, 0.214n spelled (RS:4200); two-wave
  executable: 81.16% (RS:4290). k-local greedy (RS:2976-3169): 0.168 LF steps/B + <= 0.074 phi-steps/B at L=8; 8r moves = 0.584 per byte.
- **RLBWT -> LZ77 (Policriti-Prezza)** is O(n log r) and walks all n positions
  (docs/journal/2026-11-24-algorithm-level/computational-permutation-structure/results.md:104-110;
  docs/journal/2026-11-18-pro-investigation-discussion.md:186-214). The representation programme stopped this parse (W5 763.5 ms x4; RP:42-43). Kempa
  SODA 2019 (synchronizing sets) is theory only, never implemented at n = 900k.

## E. Anchors, lanes, sampling, independent pieces
- **Anchor-first lanes** STOP (DE:242): F-bucket boundaries give K = 286-410 lanes; the longest lane is 5-24% of the block; the whole prize is 17.5 ms
  (7.3%). **Chase-lane drain** STOP (DE:271): 26.8-28.7% idle lane-steps; an extra anchor costs ~270 cycles; free anchors save <= 3.0%.
- **Labelled first-return bands at width-rule anchors** STOP (DE:94): B = 0.83-0.98r (d = r-1 proved); at w=16, B = 0.544m, 2.17x the edge bytes.
  Scoped to these anchors, "not to ... run-aligned anchor choices or a dense move-structure" FL.
- **Residual frontier (collective walk from anchors)** STOP (DE:160): best 0.954 of Open's visits. Proposition C: output-line reuse distance >= half
  the round width. **Reopen:** piece delivery with a priced later gather.
- **In-block cut-and-glue** STOP (DE:139): exact with an RLE1/CRC cocycle, but it moves span, not work (Delta <= 0.71 ms, 0.85%). Open: fewer blocks
  than workers.

## F. Prefix groups, run-text folds, their decoder (PR #4020, PR #4024)
- **Run-text-fold arms A-O** all STOP (RTF LOG.md, VM x1 core-ms vs Open inversion on the same VM, 4x transfer screens).
  - A chain partition 428.05 vs 325.59 (:36); B lazy expressions 352.52 (:46); C1 ordered two-forest 1,243.59 (:62); D maximal rays 124.97M visits
    (:72-78).
  - E2 copy index from runs: 7,352,640 factors, 872.87 vs 301.21 (:94). F1 acyclic queues: 17,465,869 feedback visits, 861.46 vs 344.85 (:110-112);
    the adversary b a^(n-1) forces n-2 feedback lanes (:114).
  - G3a sparse levels 153.77, conditional (:138). G3b masked navigation 536.21 vs 227.83 (:152); its reach filter's 53,739,628 ranks form only 526,331
    intervals, "a possible new object" (:164).
  - H at B=16: longest choice 26.357M vs 37.854M fixed visits (:168); H1 direct32 212.67 (:174); H2 486.44 with 232.24 MB of writes (:180); H3 >=
    7,621,811 demand misses (:186). I2 510.62 two-scale / 657.27 direct vs 365.61 (:200).
  - J2 partial move index 411.36 vs 358.67 (:212). J3 whole decoder: public fresh x4 1.3444, budget 2.3812 (:224); distinct 30,548.81 vs 10,973.05 ms
    (:232). K1 gapped 403.02 (:246). L1 ordered subsets 703.04-945.12 vs 327.65 (:266).
  - M1 sparse book 219.09 (:284); M2 297.28 vs 340.76 (:300); M3 complete reader, public 1.2971 (:306). N2 return trees: 96.46% unary nodes,
    10,835,148 excess contacts (:328-330). O2 context forest: classifier alone 1,103.87 vs 411.34 (:352).
- **P: minimum variable-length prefix groups** STOP (RTF README:3-34, LOG:356-376). Exact minimum for fixed successes (lambda=8): 4,882,688 groups
  (976,020 cores + 3,906,668 forced splits), 17,633,145 terminal visits and an 18,624,680 B book. Its 18,897,130 run x cell overlaps cost 139.839 ms
  on top of 91.003. Pooled, it saves 18.08 ms vs the 20 ms gate; it needs <= 3.459 ns per overlap against a 7.40 ns proxy. Two runs can force n cells.
- **P decoder built** STOP (PR #4024; PGD:3-9, 56-124). It is exact on 233/233 blocks plus 195,592 small columns, at 12.36x Open invert_runs
  (11.87-13.21). The ordered queue plus command writes cost 55.1 ns per contact (2.77 queue items each). Terminal pieces are 1.46 rows vs ~32 rows per
  Open band; cells are 5.9x bands. Even with the walk at Open's per-visit price, the rest would need 0.7-0.9 ns per op. **Reopen (PGD:120-124):** "P's
  visit count and Open-like group sizes: some 20 rows or more a group", or cells and commands built for under 1 ns each.
- **Two-stack writer** STOP (research/composition-probes/two-stack-writer-economics/findings.tsv:2-4): t=16 cold 334.2 ms = 1.19x. At t=1 visits fall
  2.45x, but 3.74M reports make a 215.8 MB phrase store and cost 1420.7 ms of prep. **Ordered phrase columns** STOP (DE:146): they remove
  39.39%/17.31% of rows but cost 8.77-10.08 / 6.78-6.99 ns per run vs 5.054/3.227 allowed.

## G. Nested strips, interval cuts, construction re-plumbing (typed holes)
- **Hole pricer** (SOH:11-39): Links->Output 90.6 ms, RawRuns->Runs 65.1, Syms->ThinQ+Strips 57.6, Strips->Bands 39.8, ThinQ+Bands->Tour 39.0.
  ThinQ+Bands->Links (0.9) and Strips->Arena (0.8) cannot pay.
- **Nested strip composition** STOP (DE:282; SOH:41-78). 83.2% of strip images lie inside one strip. It uses 863,799 nodes vs 1,802,974 and 1.50M
  dependent ops vs 2.67M steps, with the same 827,858 bands. Yet it runs 1.971x (rescue 2.103x) of build+elimination+seal, vs 0.832 needed, with 1.52x
  instructions and 2.57x mispredictions. **Reopen:** a body that cuts work without adding data-dependent branches.
- **Strip without arena node** STOP (DE:246): fixed per-strip work is 33 ns x 755,021 = 24.9 ms. **Suffix-cut union** STOP (DE:270): <= 1.183 ms vs
  2.974 needed. **Interval-cut builders** STOP: 6.51x (DE:126); fused cut 2.907x despite 76% fewer dependent steps, since a removed dependent step is
  worth ~2 ns (DE:157); wavefront 6.93x (DE:162); ordering freedom saves exactly 0 (DE:163).
- **Schur strip** 1.371x (DE:247). **Gap-unimodular** needs >= 5.001 TB of reads explicitly, or >= 429 GB by Krylov (DE:248). **One-sided promises /
  implicit first link / fenced prefixes** STOP (DE:136-138): 1.034/1.080 vs 0.762; 2.523 vs 2.431; VM x4 1.074/1.063. **Delimiter returns / descriptor
  streaming / rank folds** STOP (DE:167-171).

## H. Copies, twins, LZ-type oracles, repetition and periodicity
- **LZ77 oracle (central open obstruction; SOH:94-100, 133-139).** 42.5 B per phrase vs 7.89 B per visit; a free parse is worth 96.2 ms. It needs a
  rank at every phrase end, which is the chase's own output. A phrase-end-rank constructor must cost < 85.7 ms with output, first touch and CRC
  charged.
- **Twin copies from the adjacent rank** STOP (DE:283; SOH:102-131): exact. Twins leave 0.760 of link reads (0.712 by text order alone); 16.5M of
  26.6M adjacent rank pairs break, against 0.83M bands. The bookkeeping screen runs 3.213x the plain chase: 71.7 ms vs 17.6 allowed.
- **Row-synchronous near-copy** SCOPED (DE:140): 4.650% net (bar 2-10%), <= ~2.3 ms of walk span. **Residual square tails** STOP (DE:144): <= 4.858%
  of U_1 visits; 95.3% of local periods are > 64.
- **GUID entropy wall** (research/synthesis/open-residual-run-floor/findings.tsv:4): guid_hex is 4,192,731 visits = 31.00% of all held-out Open
  visits, from 4.72% of bytes at 1.18 B/visit. Fixed linear laws explain 0/13,525,480 residual edges
  (AT:products/2026-12-06-nonperiodic-linear-sequential-laws.md); context clocks explain <= 0.33%
  (AT:products/2026-12-06-context-clock-numeric-induction.md).
- **Whole-span reverse emission** STOP (frontier/deltas/2026-12-12-whole-span-reverse-emission.md): 3,344,746 commands (mean 58.17 B) + 15,145,485
  literal intervals; spans shatter to 1.75 B. Emission alone is 330.6-576.2 ms = 46.8-81.5% of Open end to end, before construction.
- **Retained-graph skip / precopy / early jumps** parked (RS:4395-4480): the skip removes 10-15% of visits, but they are the cheap ones (0.8% of walk
  misses); precopy copied 31.5% but cost +18% wall; early jumps (~9.6% of visits) cost a 0.058n descriptor pass.
- **Paired returns (Allsup)** STOP (RS:4704-4790): exact, and the only design below the leap bar (0.16 outer visits per run). Build Ir is
  1,584M/1,493M vs Open's 49.4M; the hybrid passes lookups (8.9%) but fails the build (138M vs 29.5M). Open question: does the pair quotient shrink
  induction? T118 bounds five controls at <= 1.55% (RS:4803).
- **Alphabet-DAG literal contraction** (research/permutation-product-probes/alphabet-dag-literal-contraction/findings.tsv:6-8): removes 45.18% of m
  but pays 2.00-2.32x. **Selective contraction + Open fallback** STOP
  (research/composition-probes/{open-selective-contraction,selective-open-fallback}/findings.tsv). 62.7% of visits lie in the 17.0% of bytes skipped
  (visit floor 0.812x). Post-wire 2.3:1 load conservation: ~1.8-2.3 loads per saved step, 1.289-1.384x. Prebuilt pi_open_v2c_16b cuts visits -35.7%
  and consumer CPU -9.9/-13.1%, prebuilt only.

## I. Grammar, SLP, recompression, cut emission, settled pieces
- **SLP during emission** KILL (DE:15, DE:16): 1.08x slower than flat spelling (DFS 1.56x); SLP rules hurt A6b-dict 1.9x. Nested-reference memo: 959
  roots save 2,386 leaf visits (RP:42).
- **Grammar-cut emission** STOP (DE:177): emission 1.652x faster (331.9 vs 489.2 us), but acquisition costs 2.07 ms/block, ~10x the 0.20 ms saved. Not
  closed: per-segment RLE1 summaries on Open's own anchors.
- **Dictionary canonicity**: global interning removes 65% of word constructions (RS:3441), but birth interning loses (DE:164). Canonicity is capped at
  40,392 orphan expansions = 1.6% of bytes (research/explorations/knuth-dictionary-canonicity/findings.tsv:5). Open's dictionary already shares 85.9%
  of output bytes (RS:4776).
- **Reimagined decoders (PR #3872)** KILLED (RD:5, 23-56, 97). P places-first: 1.0755x, 12/12 slower, with an i9 ceiling <= 15.8 ms wall (11%) even if
  emission were free (RD:56). It breaks on periodic blocks, where off[k] is not a function (RD:25). Q phrases-first: n hops, >= 18.5M commands
  (RD:51). S settled pieces: combine 14.7 ns needs ~155 B per piece vs 7.89 B; the whole fused settle is ~8.3 ms wall (RD:53).
- **Symbolic grammar CRC over pool excursions** STOP (research/composition-probes/symbolic-vertical-collective-crc/findings.tsv:4): hashes 19.70% of
  bytes, 0.795x/0.841x of the speed bar.

## J. Layouts, encodings, permutation structure, row renumbering
- **Row renumbering / cycle-order layout** STOP (DE:20): the cycle-order oracle (0.621-0.710x) loses 2.4-2.7x to contracted return maps; 81.2% literal
  visit fragmentation dominates layout.
- **Post-Open row-graph contraction** STOP (DE:21): one O(m) pass costs 394-408 ms (3.26-3.42x the constructor); a contractor must work "in
  BWT/run/bucket/band space before A6c".
- **Permutation-pattern encodings** STOP (DE:23): 0/117 separable, a 55.1% giant prime core, 112/117 fail avoidance, +1-run tables 1.60-2.32x.
- **F-bucket / digram return maps** STOP (DE:24, DE:28): m cut -75.7% (A7 0.387x), but contraction costs 108-113 ms; 76.45% of thin runs (42.54% of m)
  are w=1; prep+chase4 at 30.6 ms already exceeds ~24-25 ms.
- **Link encodings / narrow links** STOP/KILL (DE:277, DE:186): 26-30 bits per link; rebuild +0.37-0.82 ns/hop; only 1/233 blocks has m < 65,536.
  **Psi closure** STOP (DE:249-251): net 1.5/1.9 ms, free ceiling 4.2 ms. **Wide/decoupled lanes, prefetch under spelling** STOP (DE:143, DE:156,
  DE:187, DE:275): break-even ~1.9 ns per hop beyond L2-resident links, against an i9 chase of ~0.98 ns per hop.

## K. RLE1 / CRC as structure
- RLE1 is immaterial on Wikidata: run-extension bytes are 2.7e-5 of output (DE:111), with 12,026 runs; the fused settle prize is 7.2 ms (3.0%)
  (DE:243); count bytes are 0.003% of n (RS:3165). Code-keyed CRC summaries cost 50.3 ms vs a 13.3 ms PCLMUL fold (DE:124, RLE1 half untested).
  Piece-summary delivery buys nothing (DE:127). Forward-fibre summaries cost 20.29 ns per piece; state-and-length summaries along Open's induction are
  untested (DE:161). The sparse Frobenius fold is 1.059-1.089x on fresh tiles (DE:272). Seam-relative fragments: +58.2 ms of count acquisition vs a
  6.03 ms post-build saving (DE:173).

## L. Non-walk, list ranking, sorting, bounded space, demand-driven, parallel
- **Kitchen-sink non-walk replacements** lost 3.1-15.0x at n <= 900k (DE:13; docs/journal/2026-11-22-neon-teamwork-paradigm.md:29-53). Lazard-BWT,
  1Cut-BWT and BDMR make 2.2-5.7x m16 irregular accesses; MF-BSE needs 50.6-58.9 MiB; SLP expansion takes 1.5-3.6 ms.
- **Sort-based / work-efficient list ranking** (AT:products/2026-12-07-sort-gather-vs-chase-prescreen.md:54-65): every chase-4 sample (4.32-9.74
  ns/row) beat every single sort (11.27-14.52). isr ran at 69-77 ns, 14x chase-4. "List ranking lowers the depth, not the count of reads"
  (docs/journal/2026-11-24-algorithm-level.md:1103).
- **Destination-first run-space tour** STOP (DE:241): n steps; 183.1M thick-row visits become hops, 122.7-243.6 ms vs 69.2 ms deleted.
- **Bounded-space inversion** (research/explorations/bounded-inversion/README.md:5-20): sorting suffices deterministically with two linear record
  buffers, and "a requirement for n random row loads would be false". The period argument forces all but at most eight aligned column lines;
  raw-column transfers cost 19.293 active CPU ms x4. Open: scan versus sort.
- **Demand-driven row-level construction** STOP (DE:103): 5.55-8.30x. Not excluded: strip-space selective materialisation inside endpoint::induced.
  **Cooperative decoder** STOP (DE:33): never runs Open, 0.37-0.73x of 1-thread OpenCells. **Dense/difficult blocks**: on Wikidata, off-program work
  is 0.25% (DE:267); on English Wikipedia the fallback is 99% of block time and not closed (DE:267); fold 1.255-1.275x (DE:268); front-written rank
  table 0.934/0.978 vs 0.97 (DE:281).

## UNTESTED or explicitly left open (record that leaves it open)
1. Phrase-end ranks or long-copy state without the chase, under 85.7 ms (SOH:133-139). Equivalently, a Phi-sample source under 0.424 ops per sample
   (DE:134). No record tries locating only the long Phi-phrases (8.3% of r carry 90% of n, RS:4189) at sub-r cost.
2. A time-position source that returns several ordered IDs, or a whole usable range, per operation; gap jumping; several queries per record
   (LTA:316-317, 345-352). The supplied-ID arm already wins (0.880 / 0.775), so the open part is acquisition only.
3. ~17.6M visits with >= ~20 rows per group written as sequential runs, or cells and commands built at < 1 ns each (PGD:120-124).
4. The G3b reach object: 53,739,628 eventual ranks forming 526,331 intervals (RTF LOG:164), named "a possible new object" and never priced as a
   representation.
5. S-adic / substitutive codings (Rauzy-Veech-Zorich as morphisms, Bratteli-Vershik, cylinders) as an executable decoder. They are only argued in
   reviews (docs/journal/2026-11-24-algorithm-level/external/outside-review.md:193-203;
   docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis-reviews.md:98,116), and atlas/findings
   show 0 "cylinder" matches.
6. Recompression as grammar construction, as opposed to an acquisition kernel (DE:178 scope).
7. Move directory M with a measured service of <= 0.3661 ns per lookup, or deletion of its lookups (RP:346-356). Word-RAM complexity of a marked query
   at unbounded n/r (RS:2985).
8. Scan versus sort for bounded-space inversion; no general sorting lower bound (bounded-inversion README:12-16).
9. Piece delivery with a priced later gather (DE:160); cut-glue when there are fewer blocks than workers (DE:139); strip-space selective
   materialisation (DE:103).
10. First-level bands spanning L-runs, or runs read from MTF/RLE2/Huffman structure (escapes named by
    AT:products/2026-12-06-derived-text-composition-acquisition.md, DE:123's record); multi-context K >= 2 words not spelled byte by byte (DE:121,
    DE:118 K*=2).
11. Whether the paired-return quotient can shrink induction itself (RS:4803).
12. Kempa's synchronizing-set construction at n = 900k; LZ-End or BMS decoding orders (0 and 2 evidence matches, discussion only).
13. Minor items: the RLE1 half of code-keyed summaries (DE:124); state-and-length summaries along induction (DE:161); retained ranks with the retained
    tape (DE:266); the English-Wikipedia fallback (DE:267).
14. A lower bound on dependent events per L-run for any decoder class. The 1.64-1.93 figure and the < 1 bar are empirical (RS:4848-4856).
