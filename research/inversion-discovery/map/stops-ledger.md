# Map part "stops": ledger of tested premises for fundamentally different inversion routes

Compiled 24 Dec 2026 for the inversion-discovery campaign (build-free; nothing re-measured here). Every number is
quoted from the pinned record; "gate" means that record's frozen rule. Read section 0 first, then the family you
are about to propose in. A premise below may be reopened only with the changed mathematical premise its record names.

**Pins.** Master 9792490c: `DE:n` = frontier/dead-ends.tsv line n (the BRIEF's "#n" for n < 300 is this line
number); `AT:` = frontier/atlas/; `RC` = docs/journal/2026-11-24-algorithm-level/rauzy-census/results/README.md;
`RS:n` = docs/journal/2026-12-08-routing-and-spelling/README.md line n; `RP:n` = docs/journal/2026-12-21-
representation-programme.md; `LY` = docs/journal/monodromy/2026-11-10-lyndon-literature.md. Branches (read with
`git show REF:PATH`): `LTA` = origin/research/lf-text-anchors@89483dc7 research/composition-probes/lf-text-anchors/
README.md (PR #4007); `RTF` = origin/explore/run-text-fold@6e942815 research/composition-probes/run-text-fold/
{README,METHODS,LOG}.md (PR #4020); `PGD` = origin/claude/project-thread-jgmied@edda8f27 research/composition-
probes/prefix-group-decoder/README.md (PR #4024); `SOH` = origin/claude/exciting-shannon-0vsbqx@e7c6cb45
research/explorations/synth-operation-holes/README.md; `RD` = ecaa416b docs/journal/2026-12-22-reimagined-decoder.md
(PR #3872; object fetched by SHA). "x1" = the 233 Open Wikidata blocks (n 209,697,662, r 15,141,602, m 26,567,581).

## 0. Cross-cutting facts that bound every family

- **Leap bar (empirical, RS:4842-4856).** Open makes 1.64-1.93 dependent events (elimination steps + visits) per
  L-run for LIMIT 0..16; each step saved by raising LIMIT costs ~7 visits. Bar adopted (T122): a proposed decoder
  earns a full ledger only below 1 dependent event per L-run. Only paired returns (0.16 outer visits/run) were
  below it, and their build was 32x Open's Ir (section H). Not a theorem.
- **Open's operation economy (PGD:111-118).** Open: 16.3M records + 2.67M steps + 0.83M bands + 26.6M wired rows at
  ~2 ns each (VM). Prefix groups needed ~133M elementary ops. A rival doing 3x the counted ops must be 2.5x more
  efficient per op. Counting steps without pricing mispredictions mis-ranked the nested-strip body (SOH:58-61).
- **Visit-reducing objects are plentiful; acquisition is what fails.** Measured visit cuts: minimum prefix groups
  -34% (17.6M), alphabet-DAG -45% of m, selective pi_open -35.7%, twins 0.712 of link reads, tau=1 kept set 5.30M
  visits, LZ77 42.5 B/phrase vs 7.89 B/visit (worth 96.2 ms net as a free oracle on 10t_direct, SOH:94-100). In
  every case the paid constructor exceeded the saving (families C-H).
- **Per-byte (n-hop) navigation is dead even with free construction (RP:240-356; research/composition-probes/
  decoder-algebra/README.md:274).** i9 10t allowance 0.59874 core-ns/step; best layout M (Nishimoto-Tabei move
  directory) 0.7360 ns/B -> 95.40 ms decode vs 83.88 target (break-even 0.3661 ns per charged access = 1.23x the
  fastest measured chase); affine LF/Psi 1.74/1.73 ns/B; wavelet 4.28; dense Psi 6.46. Phrases-first Q: n hops >=
  116 ms wall at 1.33 ns, ~390 ms at 4.45 (RD:51). Destination-first run-space tour needs < 0.38 ns/hop, below the
  0.51 ns/row port floor (DE:241).
- **Output floors (RD:31; research/explorations/decoder-floor/README.md:7).** Fresh 838.8 MB x4 output: ~52 ms wall
  of stores at 16.14 GB/s (i9 10T); 733,009/740,934 input lines compulsory; compulsory I/O 14.541 active CPU ms x4.
  Campaign budgets: BRIEF section 3 (Runs->Output 180.85 ms x1 par_fused = 11.08 ns/run).
- **Distinct data doubles m/n** (dump-start 23.48% vs 12.67%, mean word 4.26 vs 7.89 B; RD:63-70); per-visit costs
  scale with it; the December windows raised prefix-group cost 0.786 -> 0.877 ns/row (RTF README:19-23).
- **Worst-case lower bounds in stated models.** One marked query from raw run records with an anchor = Theta(r) cell
  probes (5-symbol de Bruijn witness; word-RAM open at unbounded n/r; RS:2976-2985). One selected Phi shift, chain
  length or jump row = Omega(r) probes in the raw-record model; Fibonacci rotations defeat constant-per-piece
  bounds (RS:4283). Monotone-clock anchor builders need >= K(A) postings + K(2A-1) probes (LTA THEORY section L).

## A. Induction / elimination orders and iterations

- **Rauzy induction order census** STOP (DE:4, DE:7, RC:13-24, 86-97, 150-168). Ten orders on Open's auxiliary IET
  [0,m+n). Right-end 2,668,970 steps (24.6 ns/step); best monodromy_1279 2,223,511 (-16.69%); proved floor
  r2_E 1,831,217 (-31.39%). Free-first orders computable online but 831 ns/step (online_flat 159.6) vs break-even
  +4.9 ns/step; ceiling 1.41% (2.65% at floor) of 1-worker wall. Band count 827,858 invariant over all orders, so
  wiring/emission unchanged. Zorich: 3 same-pair spirals in 233 blocks, 1.62 sub-steps/streak (+7.5% A6b). On the
  full r-run exchange right-end is 1.812r vs 1.279r (floor 1.220r). Non-step A6b work is 48.9%. surface_dynamics
  port killed. Reopen: an order with <= +4.9 ns/step overhead, or removing non-step A6b work.
- **Lyndon/Schutzenberger-Melancon theory** (LY:19-55, tests LY dir lyndon_induction_tests.out.txt). Theorem 5: for
  every order of right-handed steps, steps = inner nodes of the derivation tree above a hinge; no order that keeps
  the Lyndon tree is cheaper than the right end; the 1.279r saving changes the grammar. Induction inverts the
  extended/bijective BWT in S steps; no paper inverts from run-length form in fewer than n LF steps or in time
  depending on r alone. Left end = right end for the inverse alphabet order. Two-run columns = Euclid by
  subtraction. "For the decoder's speed: nothing." Reopen: none stated (diagnostics only).
- **Parallel/round structure of induction (theory, RS:1830, 2089, 2243).** Largest-first needs Omega(sqrt n) rounds
  on a binary family; zero-growth stretch rounds Omega(sqrt n); ZERO-PAYMENT P-complete under log-space reductions
  (growing alphabet), then for a 40-symbol byte alphabet; Zorich phases O(d log n); phase potential fails.
  On Wikidata band-neutral recompression rounds are linear in r: median R 2,837, R/r 0.022-0.079, prods/r 1.805;
  floor 1.2203r, Rauzy 1.8122r (frontier/deltas/2026-12-08-explore--atom-type-census.md). Regular cuts: 4 in 233
  blocks (research/composition-probes/regular-points-reduction/findings.tsv:2).
- **Recompression round as acquisition kernel** STOP (DE:178). Observable-attached round (image order, overlay,
  corner typing, bipartition, stretch, first return, merge) as a band-level O(d) kernel: 182.3 cycles per live
  band-round over sum d = 6.96r, K/B 41.3 (29.2 vs shipped 1.812r); break-even 4.4 cycles; image order+overlay alone
  55; ideal 10-way split 4.1x; c>=1 rule median 1,785 rounds, sum d 151r. Reopen: recompression as a grammar
  construction (not as acquisition kernel) is explicitly not covered.
- **LIMIT / kept-set sweeps** STOP (DE:14, DE:78; research/synthesis/open-residual-run-floor/findings.tsv:3-5).
  LIMIT 16 is the knee: tau 16->8->1 cuts visits 13.53M->10.21M->5.30M but thick strips grow 1.75x->5.81x and
  bundles 1.44x->4.98x; zero-cost per-block oracle LIMIT still < 3% gate. Open1(32) beats Open1(16) by 1.7-5.4%
  held-out (DE:104) - an Open tweak, not a new route.
- **Residual elimination / closed Open (LIMIT 1->0, LIMIT 0)** STOP (DE:147; RS:4842-4848). 13.03M added endpoint
  steps remove 10.85M codes: C+E +361 ms (+59%), construction 8.26x the walk saved; break-even step 9.1 ns vs 36.7
  measured. LIMIT 0 (one band = whole block, no walk) 3.54x production; 71 Ir/step over 27.44M steps; elimination
  alone 1,952M Ir > shipped induction+wiring+walk 1,543M.
- **Interval-first elimination order** STOP (DE:152). Open's word for d ends with L[next(d)], so a one-code affine
  piece maps onto one L byte; residual 5.30M rows form 5.15M same-byte stretches -> <= 1.031 rows/piece (bar 6.1).
  "Open: none by reordering."
- **Cheaper per-row elimination step (splice contraction)** STOP (DE:155, i9 valid). 7.20 ns/row vs chase-4 5.10
  at m = 116,600 (1.41x); never below chase-4 at 16K-1M rows. Single-row splices cannot make eliminating the
  residual cheaper than walking it. Elimination micro-reshaping (DE:192, DE:237): step bound by its dependent link
  chain; i9 cycles -0.2..0.5% for a 2.2-2.8% projection.
- **Iterated contraction Open^2/Open^d, OneHop** STOP (DE:104). Cross-strip coalescence above L1 <= 0.50% of m1;
  two-level staging -8.1..-21.5% steps but unique words 1.42-1.89x, spelling 1.63-3.10x; ~83% of level-2 thick rows
  target another thick row (OneHop <= 7.9-9.7% of m1); even at C_2 = 0 the walk does not beat Open^1; paid C+E
  2.58-3.34x. Reopen: Pass1 fusion + L1=24..32 or flat-span consumers (Open tweaks).
- **Anytime/selective bucket-width induction** (AT:constructors/2026-12-02-anytime-endpoint-induction.md): visits
  -22.1% below Open (hybrid L16) yet 1.57-1.68x slower; Pass-1 stopping regret +15.5% vs <= 5% bar.
- **Two-stack contact-ownership selector** STOP (DE:172): origin mass -41.6..-47.4%, rules -19%, construction
  1.34-1.53x slower (cross-wire lookups 2-5x the savings), scratch 6.5-9.5x.
- **Gap-only contraction for selective Phi placement** (RS:4274-4296, 4359-4366). Delete the first arrow of each run
  translation, right-end induce the interior: C = b + s + K = 1.413r (0.102n) on 233 blocks vs ~0.8r budget (67.8%
  of K in phases >= 16, 85.4% width-1 losers); exact batched contraction + factored spelling 0.158n vs Open 0.1427n.
  Outcome: "use Phi as an accelerator for Open's walk" (section D/H).
- **Birth interning of W16 Cells grammar** STOP (DE:164, i9): intern_full 2.59x, bigram greedy 1.61x, intern_bw_local
  1.27x solo (0.87x only in a 10-copy standalone microbenchmark).

## B. Powers, doubling, LF^k, time-spaced anchors

- **Labelled powers LF^k as interval maps** STOP (DE:25). Pieces of LF^k = runs of the preceding-k-mer column:
  P_k/n 0.064 (k=1) .. 0.250 (k=32); at visit parity with Open (k >= 9) the table is ~5x Open's bytes (0/117 fit);
  on Open's T, P_k(T)/m 0.552-0.736 for k=1-8 (~1.8 rows/piece); composition only adds pieces.
- **Word-capped labelled doubling by independent gathers** STOP (DE:26). One round = 4.9-5.8 ns/row (~one 4-lane
  visit); visits 0.555/0.342/0.246x at r=1/2/3 but C+E4 152.6-325.9 vs 66.5 ms control. Reopen: "a constructor
  must be sublinear in m or fused into A6a/A6b and yield shared words".
- **Packed pair walk / pair doubling of Open's map** STOP (DE:135). Bytes/visit 7.72 -> 13.3 (packed) / 14.1 (pair
  codes) but paid 1.76-4.57x; oracle ceilings 0.75-0.80 ns/row = the bare independent-gather floor (0.76-1.2), so no
  separate pass can pay. "A doubled map must come from construction, not a pass."
- **Piecewise pair composition inside wiring** STOP (DE:145). 1.90 rows per affine one-code piece, 1.69 per Q1
  piece (47.5% of rows in width-1 pieces) vs bar 6.1 even with free interning; "a doubled map can only come from
  the elimination retaining longer words".
- **KKP 2-step LF2 table (Segmented)** STOP (DE:29): walk -15% but build_lf2 3.9-4.2x, net +104-121%. In-place
  LF^k contraction over the 3.6 MB table: 1.45-1.63x (research/composition-probes/segmented-inplace-lfk/
  findings.tsv:4).
- **Move-structure doubling/squaring in run space** STOP (research/composition-probes/{move-band-squaring,
  move-doubling-band-walk,move-pointer-band-squaring}/findings.tsv). O(r) M_1 from runs without sorting is exact;
  M_k band counts m8/r 1.98, m16/r 2.73, m32/r 3.88. Paid global squaring 6.02-6.43x Open (2-3 merge passes, 5.6x
  Ir, 44-110x LL misses); M_k working sets 1.25-6.20 MB/blk, doubling k halves steps but doubles ns/step; best
  (d=2 Nishimoto-Tabei balancing, 4-lane, k=16) E 347.9 ms, still 1.27-1.31x Open's whole paid C+E.
- **LF-text anchors by cyclic interval powers (Kempa section 5.1)** STOP (PR #4007; LTA:5-11, 39-57, 76-85,
  127-140, 178-229, 269-317, 345-352). Time-indexed IDs from D_t = D u LF(D) u ... u LF^(t-1)(D), forward seeds, no
  sentinel/sort; exact incl. periodic and nonclosing marks; independent final pages with RLE1 edit plan (only
  11,747 of 6.55M sampled words inspected). Counts: K/n 0.195 (16-step), 0.276 (32-step; 58.2M records, 3.62M
  used); 0.351 probes/row one-pass 16-step (0.547 rank ops incl. postings). Fresh x4 VM: paid 8/32-step 5.798x /
  10.737x; supplied 32-step table + paid queries + final pages 1.769x (0/10); supplying IDs too 0.775x. Allowance
  0.5849 ns/row (spelling kept) / 0.9192 (all incl. stores). Break-even base probe 1.0-1.6 ns; fixed-16 counts at
  1.33 ns would save 9.0%, at 4.45 ns <= 0.065%. Lower bounds (monotone clocks, H=32): regular [16,32] 1.527,
  flexible 0.806 vs 0.9192 allowance; free per-block H oracle <= 0.065% at 4.45 ns. 12 alternatives A-L (lazy
  subqueries >= 0.226 probes/row; adaptive jumps 0.83; schedule reversal J 0.896 screen but paid 57.7). Reopen:
  "a different source of time positions [that returns] several ordered IDs or a whole usable range in one
  operation as part of construction"; also jumping unseen gaps / several queries per record (LTA:316-317).
- **Radix inline wire (short chains share a 4-byte link)** STOP (DE:276; AT:constructors/2026-12-24-radix-inline-
  wire.md). 96-symbol pairs cut 26.53% of visits (7.12M of 26.57M) at 7.0-7.2x local constructor = +1.81 ns/row vs
  0.489 allowance.
- **Run-gcd uniform quotient** STOP (DE:133): q = 1 on 453/453 blocks; Wikidata 71.7% of runs have length 1.

## C. Derived columns, derived BWT, move structures, routing (Dec 6-7 campaign)

- **Derived column from bands** STOP (DE:114). v4d's 741,512 bands = derived column runs exactly; C+E still 2.46-
  2.84x four-lane Open: elimination ~70% of C is shared. Reopen: L_D's runs without eliminating the n-m non-anchor
  rows (new mechanism).
- **Section-slice projection** STOP (DE:115). Trie nodes of I(top_3gram) are contiguous L slices = projection of
  L_D; but 16.32M interval pieces = 1.36x v4d steps (rule <= 0.8x); 98.8% of trie nodes unary (jumping them = band
  composition = induction); MTF-readable slice decides 6.27% of L_D boundaries. Excludes a cheaper composed
  chain-jump.
- **Irreducible-chain derived runs** STOP (DE:116). r_D(I)-1 = #L-run boundaries whose pair-LF chain enters I
  (exhaustive + 116 blocks); walking costs 0.532n (0.428n fused) vs 0.25n; 9.87% of chains carry 90.3% of mass;
  selection undecidable by any window of radius < n-5. Open: RLE2 global certificate for the ~10% long chains.
- **Derived-column move structure** FAIL (DE:117). 8 B records: 1.273x/1.274x warm vs packed edges (bar <= 1.05x);
  branchy fast-forward 47.7/visit; image-aligned refinement collapses to one band per anchor: at the fixpoint a
  single-cycle return map forces width 1 (width <= number of cycles).
- **Depth-one routing acquisition (all-sigma Schur complement / alphabet halving)** STOP (DE:118). Identities exact;
  De Bruijn staircase 16.90x r(L); Wikidata 26.57M runs (3.54x r); best halving 1.240n vs <= 0.50n. Open: single-
  letter factored multi-context constructor (breaks even at K*=2 in E_sub).
- **Composition along the context tree** STOP (DE:122, DE:123). Chain/direct 0.9818x at depth 8 (<= 0.90x), trie
  0.7825x (<= 0.50x); floor F(T) = L-run pieces outside T = 0.9938 r(L) for any word-valid chain from L-run bands.
  Named escapes: first-level bands spanning L-runs, or runs from MTF/RLE2/Huffman structure.
- **Union-root acquisition** PASS-but-dear (AT:products/2026-12-07-union-root-acquisition.md): one root 0.3145n vs
  1.597n separately; still 4.27x Open's edges.
- **Run-space wavefront constructors for derived_select_rle_u8** STOP i9 (DE:121, DE:128, DE:159). 13.56M moves,
  23.57M walked + 10.95M reused spelling steps; 1.143-1.379x v4d, 2.08-3.00x four-lane Open; wavefront+spelling
  214-267 ms > v4d elimination+interning 158-161. Reopen: words not spelled byte by byte (multi-context K >= 2) or
  a constructor avoiding ~24M spelling LF steps.
- **Monochromatic composed jumps / BWT-direct return boundaries (Weiner links)** STOP at stage 2
  (AT:constructors/2026-12-06-monochromatic-composed-jumps.md; AT:products/2026-12-06-bwt-direct-return-
  boundaries.md). 86.33% of non-hitting L-run boundaries vanish at step 0, but 1.62M seeds still need 13.56M pair
  translations; width>=2 pair-domain squaring fragments 94.26M chain mass into 28.07M pieces (0.269n, 2.34x v4d).
- **Online top-3-gram constructors** (AT:constructors/2026-12-02-top3gram-*): best v5h C+E 1.56-1.65x four-lane
  Open; prebuilt consumers beat F4a but no online constructor pays. Dense corpora (DE:120): 0/34 dense blocks
  (r/n >= 0.21) pass even with exhaustive in-tree oracles; inside Open, top_1gram '"' clears all gates.
- **Cross-block return-word reuse** STOP (DE:132): previous block covers 0.0254 of dictionary bytes (control 0.0286);
  80.1% of bytes single-use words.

## D. r-index / Phi / SA samples / certificates

- **Long-chain global certificate** FAIL (DE:119). Chains are the r-index Phi-phrases; the exact certificate is the
  run-boundary SA samples at 1.68r (0.121n, Cells' own induction); certificate + walk + spelling 0.276n vs 0.25n;
  free certificate 0.155n > OpenCells 0.130n; RLE2-shape certificates keep 99% of hits only with 71.9% of
  boundaries.
- **Phi-certificate run budget** STOP (DE:134). Budget per run-start sample c* = V/r - 1 - |I|/r = 0.424 aggregate
  (-0.058..0.759 per block); 0/116 blocks admit one operation per sample; best exact source pays 1.68-1.87; OpenCells
  makes 1.71-1.98 visits per L-run. Reopen: a sub-0.42-per-sample source that also pays the uncharged terms.
- **Phi-copy spelling identity** (AT:products/2026-12-07-phi-copy-spelling.md): copying derived run-head words along
  Phi needs exactly the L-run starts on cycles meeting I as literals (= r on a primitive block).
- **Phi-copy route self-location** STOP (DE:141): literals write run-end locations to an r-entry table; D = 0.159n
  vs OpenCells 0.130n; floor F = r literal LF steps = 0.072n; write/read cycles 0.066-0.087n.
- **Phi-chain step locality** STOP (DE:142): kappa_O = 0.637 at four lanes (closed >= 0.62); D_C + chain walk >=
  0.131n with everything else at one OpenCells visit.
- **Phi-phrase anatomy (oracle SA; RS:4189-4200).** Median phrase length 1; length >= 16: 8.3% of r carry 90.0% of n;
  >= 64: 4.2% carry 80.0%; >= 256: 1.6% carry 56.4%. Bidirectional: SA-order dependency depth 4,233; text-order
  passes resolve 7.5/3.7/2.8% of n. One-way parse k=1: 78.6% coverage at L=16 (0.214n spelled); two-wave executable
  81.16% (RS:4290). k-local greedy parse (RS:2976-3169): k=1 emitter, 0.168 LF steps/B + <= 0.074 phi-steps/B at
  L=8; 8r moves = 0.584 per byte; forward LCPs worth ~20 points, needed lazily.
- **RLBWT -> LZ77 (Policriti-Prezza)**: O(n log r) time, walks all n positions (docs/journal/2026-11-24-algorithm-
  level/computational-permutation-structure/results.md:104; docs/journal/2026-11-18-pro-investigation-discussion.md
  :186-214); representation programme stopped "the same parse" (W5 scenario 763.5 ms x4, RP:43). Kempa SODA 2019
  (synchronizing sets, sublinear in n): theory only, no implementation at n = 900k.

## E. Anchors, lanes, sampling, independent pieces

- **LF-text anchors** (#4007): see section B.
- **Anchor-first lanes** STOP (DE:242): lane boundaries from an F bucket (K = 286-410), longest lane 5-24% of block;
  whole prize 17.5 ms (7.3%) = chase headroom to all-L1 hops on 456 KB of links; lanes register-bound at 8.
- **Chase-lane drain** STOP (DE:271): idle lanes 26.8-28.7% of lane-steps; extra anchor ~270 cycles in
  Program::record; free anchors would save <= 3.0% of record+emit.
- **Labelled first-return bands at width-rule anchors** STOP (DE:94): B = 0.83-0.98r at every width 2-64 (d = r-1
  proved); at w=16 B = 0.544m, 16 B/band = 2.17x the 4 B/anchor edge table; pays only once m >~ 4r. Scoped to these
  anchors; run-aligned anchors or dense move-structure FL not excluded.
- **Residual frontier evaluation (collective walk from anchors)** STOP (DE:160): best 0.954 of Open's visits;
  Proposition C: mean output-line reuse distance >= half the round width for any processing order. Not covered:
  delivery in pieces with a priced later gather.
- **In-block cut-and-glue** STOP (DE:139): exact for any permutation via C(X+T) = C(X)+C(T.L(X)) with RLE1/CRC
  cocycle; splitting moves span not work: Delta <= 0.71 ms (0.85%). Open: fewer blocks than workers; piece
  delivery.
- **Certify anchor coverage** (AT:products/2026-12-02-anchor-coverage-query-bound.md): proved tight point-query
  bound for cycle coverage (no price).

## F. Prefix groups, run-text folds and their decoder (#4020, #4024)

- **Run-text-fold series A-P** all STOP (RTF LOG lines given; VM x1 core-ms vs Open inversion ~290-430 ms on the
  same VM, 4x transfer screens). A first chain partition 428.05 ms alone (LOG:36); B lazy expressions 352.52 (LOG:46);
  C1 ordered two-forest geometry 1,243.59 (LOG:62); D bare maximal rays 124.97M non-terminal visits (LOG:78); E2
  copy index from runs 7.35M factors, 872.87 ms (LOG:94); F1 acyclic queues 17.47M feedback visits, 861.46 ms
  (LOG:110; adversary b a^(n-1) forces n-2 feedback lanes); G3a sparse doubled levels 153.77 ms C, conditional
  (LOG:138); G3b one-read masked navigation 536.21 ms (LOG:152); H families at B=16: longest-choice 26.36M visits vs
  37.85M fixed (LOG:164); H2 dense O-rank dispatch 486.44 ms, 232 MB writes (LOG:180); H3 >= 7.62M demand misses
  (LOG:186); I2 two-scale 510.62 ms (LOG:200); J2 partial move index 411.36 ms -> J3 whole decoder 1.3444x public
  fresh x4, 2.3812x budget (LOG:212-226); K1 gapped atoms 403.02 ms (LOG:242); L1 ordered subsets base > 413 ms
  (LOG:266); M1 sparse cyclic book 219-562 ms, M2 rising writes 297 ms, M3 complete reader 1.2971x public (LOG:284-
  310); N2 disjoint return trees 1,300 ms, 96.46% unary nodes, 10.8M excess contacts (LOG:328); O2 deterministic
  context forest: exact classifier 1,103.87 ms vs Open 411.34 (LOG:352).
- **P: minimum variable-length prefix groups** STOP (RTF README:3-34, METHODS section P, LOG:370). Exact minimum
  for fixed successes (lambda=8): 4,882,688 groups (976,020 cores + 3,906,668 forced splits), 17,633,145 terminal
  visits, 18.6 MB book; 18,897,130 run x cell overlaps. At 7.40 ns/intersection: -7.07 ms; pooled +18.08 ms vs the
  20 ms gate (needs <= 3.459 ns per overlap). Two runs can force n cells.
- **P decoder built** STOP (PR #4024; PGD:3-9, 56-124): exact 233/233 + 195,592 small columns; 12.36x Open
  invert_runs (11.87-13.21). Ordered queue + command writes 55.1 ns/contact (2.77 queue items per contact;
  terminal pieces 1.46 rows vs ~32 rows per Open band; 4.9M cells = 5.9x bands). Floor: even with the walk at
  Open's per-visit price, everything before the walk would need 0.7-0.9 ns per op. Reopen: "a representation with
  P's visit count and Open-like group sizes (~20+ rows a group, commands written in sequential runs), or a
  constructor that builds cells and commands for under one nanosecond each".
- **Two-stack writer economics** STOP (research/composition-probes/two-stack-writer-economics/findings.tsv:2-4):
  t=16 cold 334.2 ms = 1.19x Open eval-only; t=1 cuts port visits 2.45x (19.32 B/visit) but 3.74M unique reports
  explode the phrase store to 215.8 MB (> output) and 1,420.7 ms prep.
- **Ordered phrase columns (pre-Open)** STOP (DE:146): remove 39.39%/17.31% of rows but cost 8.77/10.08 and 6.99/6.78
  ns per input run vs 5.054/3.227 allowed.

## G. Nested strips, interval cuts and other construction re-plumbing (typed holes)

- **Hole pricer** (SOH:11-39): largest budgets Links->Output 90.6 ms, RawRuns->Runs 65.1, Syms->ThinQ+Strips 57.6,
  Strips->Bands 39.8, ThinQ+Bands->Tour 39.0; ThinQ+Bands->Links 0.9 and Strips->Arena 0.8 cannot pay.
- **Nested strip composition** STOP (DE:282; SOH:41-78). A strip's image lies inside one strip 83.2% of the time;
  863,799 nodes vs 1,802,974, 1.50M dependent ops vs 2.67M steps, same 827,858 bands; yet 1.971x (v2 2.103x) of
  build+elim+seal vs 0.832 needed: 1.52x instructions, 2.57x mispredictions. Reopen: a body that cuts work without
  adding data-dependent branches (price mispredictions beside steps).
- **Strip without arena node** STOP (DE:246): fixed per-strip work 33 ns x 755,021 = 24.9 ms; arena-free saves
  <= 0.9% warm.
- **Interval-cut builders for fixed:GF:1:4** STOP (DE:126 6.51x; DE:157 fused cut 2.907x, 76% fewer dependent steps
  but construction +6,163 us/block for 176 us walk saving, a removed dependent step worth ~2 ns; DE:162 wavefront
  6.93x, level 1 31 ns/piece; DE:163 ordering freedom saves exactly 0 at head-byte bucket boundaries).
- **Suffix-cut union** STOP (DE:270): <= 632,144 of 2,668,970 levels, <= 1.183 ms vs 2.974 needed.
- **Schur strip complement** STOP (DE:247): 1.371x BM8. **Gap-unimodular** STOP (DE:248): explicit coefficients
  >= 5.001 TB reads; Krylov >= 128 applications (>= 429 GB).
- **Promises / first links / fenced prefixes** STOP (DE:136 1.034-1.080x vs 0.762; DE:137 visits -33.33% but queue
  wire 2.523x vs 2.431 allowed; DE:138 -27.06% logical visits, VM x4 1.074/1.063).
- **Delimiter returns / descriptor streaming / rank folds** STOP (DE:167-171): instruction screens all exceed what
  they remove (e.g. fold 650.8M Ir vs avoidable assembly 3.3-48.4M).

## H. Copies, twins, LZ-type oracles, repetition and periodicity

- **LZ77 oracle (central open obstruction)** (SOH:94-100, 133-139; DE:283). 42.5 B/phrase vs 7.89 B/visit; free
  parse worth 96.2 ms net on 10t_direct; needs suffix positions/LCPs and a rank at every phrase end = the chase's
  output. A phrase-end-rank constructor must cost < 85.7 ms with output, first touch and CRC charged.
- **Twin copies from the adjacent rank** STOP (DE:283; SOH:102-131). Exact; twins leave 0.760 of link reads (0.712
  by text order alone); 16.5M of 26.6M adjacent rank pairs break; bookkeeping (twin bits, rank log, scatter,
  probes) 3.213x the plain 12-lane chase: 71.7 ms vs 17.6 allowed.
- **Row-synchronous near-copy** SCOPED (DE:140): copies that also supply rows by constant-offset replay save 4.650%
  net (bar 2-10%), <= ~2.3 ms of walk span before any constructor.
- **Residual square tails (periodicity generation)** STOP (DE:144): <= 412,236 of 8,485,986 U_1 visits (4.858%, null
  3.178%); 95.3% of U_1 cuts have local period > 64; remaining structure is sub-square copy-at-distance.
- **GUID entropy wall** (research/synthesis/open-residual-run-floor/findings.tsv:4): guid_hex alone = 31.0% of ALL
  held-out Open visits (4.19M) from 4.72% of bytes at 1.18 B/visit; no run contraction or generation removes them.
  Fixed linear generators explain 0/13,525,480 residual edges (AT:products/2026-12-06-nonperiodic-linear-sequential-
  laws.md); context clocks replace <= 0.33% of edges (AT:products/2026-12-06-context-clock-numeric-induction.md).
- **Whole-span reverse emission of placed copy programs** STOP (frontier/deltas/2026-12-12-whole-span-reverse-
  emission.md): 3,344,746 commands (mean 58.17 B) + 15,145,485 literal intervals; eager spans shatter to 1.75 B;
  SCC-condensed emission exact, 241x faster than byte order, yet emission alone 330.6-576.2 ms = 46.8-81.5% of Open
  1T end-to-end before construction (6,017 ms upstream).
- **Retained-graph skip / precopy / paired early jumps** parked (RS:4395-4480): skip removes 10-15% of Open's visits
  but they are the cheap ones (0.8% of the walk's L2 misses); 27 Oct precopy 31.5% copied, +18% wall; early jumps
  net ~9.6% of visits, descriptor pass 0.058n exceeds it.
- **Paired returns (Allsup thesis)** STOP as performance candidate (RS:4704-4790). Exact; d interrupted pairs =
  minimum odd-characteristic commuting rank; 0.16 outer visits/run (the only design below the leap bar); bounded
  reader 1,584M build Ir vs Open 49.4M, dense reader 1,493M; retained-row hybrid passes lookups (8.9% of Open) but
  fails build (138M vs 29.5M). Centraliser of an n-cycle is <LF>, so exceptions carry information on any primitive
  block. Open question: can the pair quotient shrink the induction (T118 five controls: <= 1.55%, RS:4803).
- **Alphabet-DAG literal contraction** (research/permutation-product-probes/alphabet-dag-literal-contraction/
  findings.tsv:6-8): removes 45.18% of m (static order, K=3) but paid +1.33..+1.93 ms i9 = 2.00-2.32x.
- **Selective contraction + Open fallback** STOP (research/composition-probes/{open-selective-contraction,
  selective-open-fallback}/findings.tsv): 62.7% of Open visits sit in the 17.0% skipped U_1 bytes at 2.09 B/visit
  (visit floor 0.812x); post-wire 2.3:1 load conservation: every edge contractor loads ~1.8-2.3 rows per saved step
  (1.29-1.38x slower); prebuilt pi_open_v2c_16b cuts visits -35.7% and consumer CPU -10..-13% (prebuilt only).

## I. Grammar, SLP, recompression, cut emission, settled pieces

- **SLP during emission** KILL (DE:15): copy_within expansion 1.08x slower than flat L2 spelling (DFS 1.56x); 8 B SLP
  rules hurt A6b-dict 1.9x (DE:16). Nested-reference memo (B4): 959 repeat roots save 2,386 leaf visits (RP:42).
- **Grammar-cut emission** STOP (DE:177): nine cuts/block from the bare-orbit grammar; emission 1.652x faster (331.9
  vs 489.2 us) but acquisition 2.07 ms/block given Open's grammar, ~10x the saving. Not closed: piece RLE1/CRC finish
  from per-segment RLE1 summaries on Open's own anchors (needs no acquisition).
- **Recompression** (section A): kernel 41x; rounds linear in r on Wikidata; grammar construction untested.
- **Canonical word names / dictionary canonicity**: global interning removes 65% of word constructions (RS:3441) but
  birth interning loses on the i9 (DE:164); canonicity value capped at 40,392 orphan expansions = 1.6% of output
  bytes (research/explorations/knuth-dictionary-canonicity/findings.tsv:5). Open's dictionary already shares 85.9%
  of output bytes (17,372 words for 895k visits, RS:4776).
- **Reimagined decoders** KILLED (RD:5, 25-59, 128-129): P places-first 1.0755x vs production layout (12/12 slower),
  ceiling <= 15.8 ms wall even with free emission, breaks on periodic blocks (off[k] not a function); Q phrases-first
  needs n hops (copy program >= 18.5M commands); S settled pieces: CRC combine 14.7 ns, break-even ~155 B/piece vs
  7.89 B, whole fused settle ceiling ~8.3 ms wall.
- **Symbolic grammar CRC over pool excursions** STOP (research/composition-probes/symbolic-vertical-collective-crc/
  findings.tsv:4): hashes 19.70% of bytes but 0.795x/0.841x of the speed bar.

## J. Layouts, encodings, permutation structure, row renumbering

- **Row renumbering / cycle-order layout** STOP (DE:20): frequency conjugation null; even the cycle-order oracle
  (0.621-0.710x) loses 2.4-2.7x to contracted return maps: 81.2% literal visit fragmentation dominates layout.
- **Post-Open row-graph contraction** STOP (DE:21): one O(m) pass over 13.53M row edges 394-408 ms VM (3.26-3.42x
  Open constructor); "any profitable contracted return-map constructor must operate in BWT/run/bucket/band space
  before A6c row wiring".
- **Permutation-pattern encodings of Open's T** STOP (DE:23): 0/117 separable; 55.1% giant prime core; short-pattern
  avoidance fails on 112/117; strict +1 run tables 1.60-2.32x.
- **F-bucket / digram contracted return maps** STOP (DE:24, DE:28): fb_elim cuts m -75.7% and A7 to 0.387x but
  contraction costs 108-113 ms; 76.45% of thin runs (42.54% of m) are w=1 singletons; bare prep+chase4 (30.6 ms)
  already exceeds the ~24-25 ms budget. Prebuilt witnesses f1a/f1b/f4a: consumer 25.9-40.1 vs 80.2 ms but offline
  build 8.8-11.3 s (frontier/atlas/catalog.json targets).
- **Wired-link encodings / narrow links** STOP/KILL (DE:277, DE:186): self-contained link needs 26-30 bits; rebuild
  +0.37-0.82 ns/hop; best net ~0.5%; 1/233 blocks has m <= 65,536.
- **Psi-closure decay** STOP (DE:249-251): literal pairs rank-contiguous 99.4%, literal bands already maximal; net
  1.5-1.9 ms; coalescing adjacent literal bands 3.5-4.0 ns per removed band.
- **Wide/decoupled chase lanes, prefetch under spelling, register-lean lanes** STOP (DE:187, DE:275, DE:143, DE:156):
  the shipped 8-12 lanes are near the latency regime; break-even ~1.9 ns/hop beyond L2-resident links.

## K. RLE1 / CRC as structure

- RLE1 is immaterial on Wikidata: 5,668 of 209,700,196 bytes are run-extension bytes (DE:111); 12,026 RLE1 runs;
  folding RLE1+CRC into the tour step prizes 7.2 ms (3.0%) (DE:243); count bytes median 0.003% of n (RS:3162).
- Per-code CRC summaries: summary chain 50.3 ms vs PCLMUL fold 13.3 ms; combines 14.7 ns each (DE:124; RLE1 half
  untested). Piece-summary delivery buys nothing measurable (DE:127). Forward fibre CRC registers 20.29 ns/piece
  (DE:161; state-and-length summaries along Open's induction untested). Sparse Frobenius fold 1.06-1.09x on fresh
  tiles (DE:272). Seam-relative fragments: count acquisition +58-72 ms vs 6 ms saved (DE:173).

## L. Non-walk, list ranking, sorting, external memory, bounded space, demand-driven

- **Kitchen-sink non-walk replacements** lost 3.1-15.0x natively at n <= 900k (DE:13; docs/journal/2026-11-22-neon-
  teamwork-paradigm.md:29-53): Lazard-BWT, 1Cut-BWT, BDMR (Q = 2.2-5.7x m16 irregular accesses), MF-BSE (50.6-58.9
  MiB scratch), SLP expansion 1.5-3.6 ms; Open's edges (351-798 KiB) already fit L2/L3.
- **Sort-based / work-efficient list ranking** VOID-but-directional (AT:products/2026-12-07-sort-gather-vs-chase-
  prescreen.md:54-65): at m = 116,600 every chase-4 sample (4.32-9.74 ns/row) beat every single-sort sample
  (11.27-14.52); isr (only O(m) non-chasing ranker) 69-77 ns = 14x chase-4 up to 2^24; Wyllie dearer. "List ranking
  lowers the depth, not the count of reads" (docs/journal/2026-11-24-algorithm-level.md:1103).
- **Destination-first run-space tour** STOP (DE:241): n steps; 183.1M thick-row visits become hops: 122.7 ms at 0.67
  ns (L1) vs 69.2 ms of strips+induction+wiring deleted; 5.7-6.8% of output intervals hold >= 2 input run starts.
- **Bounded-space inversion** (research/explorations/bounded-inversion/README.md:5-20): sorting suffices
  deterministically with two linear record banks; n random row loads are not required; period argument forces all
  but 8 aligned column lines; raw-column transfers 19.293 active CPU ms x4. Open: scan versus sort.
- **Demand-driven / lazy row-level construction** STOP (DE:103): 5.55-8.30x; 5.87% singleton rows carry 42.6% of
  bytes at 57.2 steps/row. Not excluded: strip-space selective materialisation inside endpoint::induced.
- **Cooperative / in-block parallel** STOP (DE:33, DE:139): Amdahl limits whole-block gain to 5-6%; cutting moves span.
- **Difficult/dense blocks** (DE:267, DE:268, DE:281): Wikidata non-Open work 0.25% of block time; on English
  Wikipedia the fallback is 99% of block time and NOT closed; letter entry-folding 1.255-1.275x.

## UNTESTED or explicitly left open (with the record that leaves it open)

1. A constructor of phrase-end ranks / long-copy state without the chase, < 85.7 ms (SOH:133-139); equivalently a
   Phi-sample source below 0.424 operations per sample that also pays the uncharged terms (DE:134). No record
   attempts locating only the 8.3% of Phi-phrases (>= 16 B) that carry 90% of n by a sub-r-cost discovery.
2. An anchor/time-position source returning several ordered IDs or a whole usable range per operation during
   construction; jumping unseen gaps; answering several queries from one record (LTA:316-317, 345-352).
3. A representation with ~17.6M visits and >= ~20 rows per group (sequential command runs), or cells+commands built
   at < 1 ns each (PGD:120-124).
4. S-adic / substitutive (Rauzy-Veech-Zorich as morphisms, Bratteli-Vershik, cylinder sets) as an executable decoder:
   only argued in reviews (docs/journal/2026-11-24-algorithm-level/external/outside-review.md:193-203;
   docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis-
   reviews.md:98,116); `frontier.py evidence --source atlas|findings cylinder` = 0 matches; no census or price.
5. Recompression as a grammar construction, as opposed to an acquisition kernel (DE:178 scope).
6. Move directory M with a measured service rate <= 0.3661 ns per charged access on its 0.6-2.2 MB footprint, or a
   way to delete its lookups (RP:346-356). Word-RAM complexity of one marked query at unbounded n/r (RS:2985).
7. Scan versus sort for bounded-space inversion; no general sorting lower bound (bounded-inversion README:12).
8. Delivery in pieces with a priced later gather (DE:160); single-block latency with fewer blocks than workers or
   piece delivery (DE:139).
9. Strip-space selective materialisation inside endpoint::induced (DE:103); first-level bands spanning L-runs or
   runs read from MTF/RLE2/Huffman structure (DE:123 escapes); RLE2 global certificate for the ~10% long chains
   (AT:products/2026-12-06-irreducible-chain-derived-runs.md); multi-context K >= 2 words not spelled byte by byte
   (DE:121).
10. Whether the paired-return quotient can shrink the induction itself rather than the walk (RS:4782; T118's five
    controls only bound <= 1.55%).
11. Kempa SODA 2019 synchronizing-set construction at n = 900k (never implemented); LZ-End and BMS decoding orders
    (0 and 2 discussion-only evidence matches).
12. Smaller items left open by their records: RLE1 half of code-keyed summaries (DE:124; but RLE1 is 0.003% of
    bytes); state-and-length summaries glued along Open's induction on D (DE:161); retained ranks combined with the
    retained tape (DE:266); English-Wikipedia fallback inversion (DE:267, outside the Wikidata x1 budget).
13. A proof of the leap bar: no lower bound exists on dependent events per L-run for any decoder class; the 1.64-1.93
    figure and the < 1 bar are empirical (RS:4848-4856). Lower bounds exist only for raw-record cell probes and
    monotone clocks (section 0).
