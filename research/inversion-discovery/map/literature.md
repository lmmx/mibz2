# Map part "literature": exact inverse-BWT results whose work scales with compressed structure

Status: COMPLETE (round 0, build-free). Citations web-checked 24 Dec 2026 unless marked unverified;
repo pins at master 9792490c unless branch@sha. Marks: **[A]** applies, **[C]** applies only with the
named changed premise, **[N]** does not apply; all judged against the s0 price line incl. construction.
Replay: `python3 map/literature/{lexparse_count,lexparse_dir,lexparse_check,plcp_check}.py`; ANALYSIS ONLY.

## 0. Parameters and the price line (derived; replay: arithmetic in section 0 of this file)

- Per block (233 Open blocks, data/wikidata/manifest.tsv): n = 899,990; r = 64,985 (47,936-179,972);
  n/r = 13.85; sigma ~ 100; LZ77 z ~ n/42.5 = 21,200 (BRIEF.md s4), z/r ~ 0.33.
- log2 n = 19.78, log2 r = 15.99, log2(n/r) = 3.79, log2 log2 n = 4.31, log_sigma n = 2.98.
  r log2(n/r) = 0.274 n; r log2 n = 1.43 n; r log2^2 n = 28 n; log2^4 n = 1.5e5; r log2^9 n = 3.0e16.
- Whole call (holes-output.txt, par_fused, x1, after 3% bar): Runs->Output 180.85 ms = 776 us/block
  = 0.862 ns/output byte = 11.9 ns/maximal run; after CRC 10.09 + stores 3.56 ms floors 0.797 ns/B.
- Central obstruction ceiling (BRIEF s4, #283 note): phrase-end ranks without the chase < 85.7 ms
  = 368 us/block = 5.66 ns/run = 17.4 ns per LZ77 phrase = 0.41 ns/B.
- The task's ~0.75 ns/B sits between 0.797 (after floors) and 0.759 (after floors and a second 8.05 ms
  bar). Output floor is not the obstacle: n log2 sigma / 64 = 93K words/block; the permutation is.
- Rule of thumb: r log2 n unit steps (1.43 n) fit the whole call only at < 0.60 ns each; every r polylog n
  theorem is vacuous here (n/r = 13.85 < log2 n). Open's chase already does 0.127 dependent visits per
  byte (n/m = 7.89) at 1.25 ns/row (i9, BRIEF s3): a rival needs fewer or cheaper dependent steps.

## 1. New oracle census (6 blocks: fit 1, 69, 148; held-out 218, 311, 399)

Cyclic lex-parse (NOP 2021 Def. 11: phrase at text i copies from the previous row's rotation,
length lcp[isa[i]]): **v = 0.383 r = 0.207 m (Open retained rows) ~ 1.08 z; n/v = 39.2 B** (vs 7.89 B
per Open visit). Lengths are skewed: median 3 B, q90 71-81 B, q99 ~890 B, max 4,819; explicit
phrases = 88-89/block (F-bucket heads). Blocks 1/218/399: sources earlier in text for 48-50% of phrases,
54-65% of bytes (rest forward: bidirectional); start rows that are L-run heads 76-78%. Check: block 218
every phrase copies exactly from Phi(i) and none extends (lexparse_check.py: 0 mismatches).
Meaning: the BWT's row-adjacent copies (source row x-1) are as compact as LZ77 here (v << 2r); what is
missing is the parse's *coordinates*: lcp[x] at phrase-start rows and source text positions sa[x-1].

## 2. Entries

### 2.1 Run-length FM-index, r-index, Phi, toehold
- [N] Makinen, Navarro, "Succinct suffix arrays based on run-length encoding", Nordic J. Computing
  12(1):40-66 (2005); CPM 2005 LNCS 3537:45-56. RLFM: LF by rank over run heads, O(r)-word flavour.
  Here: n dependent LF steps, each behind a rank; at Open's own chase floor (0.51 ns/row, i9, BRIEF s3)
  n steps alone are 59% of the 0.862 ns/B line, against the chase's m = 0.127 n visits. Per-byte walk.
- [N] Gagie, Navarro, Prezza, "Fully functional suffix trees and optimal text searching in BWT-runs
  bounded space", J. ACM 67(1):2:1-2:54 (2020), doi 10.1145/3375890 (arXiv:1809.02792; SODA 2018).
  arXiv numbering: Def. 2 Phi(i) = SA[ISA[i]-1]; Lemma 2 toehold; Lemma 3 Phi by predecessor over the
  run-induced phrase starts + neighbour samples (2r samples); Thm 4 (s5.1) text access in O(r log(n/r))
  words, O(log(n/r) + l log sigma / w) per substring; s6 RLCFG O(r log(n/r)) on the *differential LCP*.
  (JACM numbering: LF-as-r-intervals is Lemma 5.2; monodromy audit docs/journal/monodromy/
  2026-11-10-rauzy-veech.md:1069-1072.) Here: the 2r samples are text positions of run-boundary rows,
  i.e. a full traversal (#119: certificate = run-boundary SA samples at 1.68 r = 0.121 n); Phi walks
  SA in row order; the access structure is built by an LF-guided scan (audit :1120-1127).
- [N] Bannai, Gagie, I, "Refining the r-index", TCS 812:96-108 (2020) (arXiv:1802.05906; CPM 2018,
  LIPIcs 105:7): simpler r-index; online LZ77 as the RLBWT grows, O(n log r). Per-byte, log factor.

### 2.2 Move structures (O(1) LF/Phi per step, still n dependent steps)
- [N] Nishimoto, Tabei, "Optimal-time queries on BWT-runs compressed indexes", ICALP 2021, LIPIcs
  198:101:1-101:15 (arXiv:2006.05104), s3: balanced intervals (<= 2r, each output interval hit by <= 3
  inputs) give LF and Phi^-1 in O(1), O(r) words; text recovery by n moves (Thm 11, audit :1123).
- [N] Brown, Gagie, Rossi, "RLBWT tricks", SEA 2022, LIPIcs 233:16:1-16:16 (arXiv:2112.04271):
  <= (d/(d-1)) r intervals for d >= 2, space/time trade-off.
- [N] Zakeri, Brown, Ahmed, Gagie, Langmead, "Movi: a fast and cache-efficient full-text pangenome
  index", iScience 27(12):111464 (2024), doi 10.1016/j.isci.2024.111464; Bertram, Fischer, Nalbach,
  "Move-r: optimizing the r-index", SEA 2024, LIPIcs 301:1; Dinklage et al., "RLZ-r and LZ-End-r",
  arXiv:2507.17300 (SPIRE 2025). Query engines (predecessor is Move-r's bottleneck), not inversion.
- [N] Brown, Langmead, "Bounding the average move structure query...", SEA 2026, LIPIcs art. 9
  (arXiv:2602.11029): capping, mean fast-forward <= c+1, O(r) build; inversion 83-98 ns per LF query as
  one chain (Table 2, d = 16; docs/journal/2026-10-27-mlp-scheduling-and-run-structures.md:156-190).
- [N] Brown, Sanaullah, Zhang, Langmead, "Optimal-time move structure construction", arXiv:2603.22147
  (v4 Oct 2026): O(r) build of pi and pi^-1 together; first O(n)-time LCP from an RLBWT (n moves).
  Here (repo-measured, mlp-scheduling...md:205-214): psi intervals 0.0722 n; capped c = 8: 0.0787 n
  intervals, 0.534 fast-forwards/step, 572 kB/block (> 256 KB L2). #42 (docs/journal/
  2026-10-27-move-structure-walk.md:1-10): one chain -59..-63% vs the plain chain, but a 32-lane walk
  +90..+108% vs the then build+room walk. Beat? no: >= 1 dependent move per byte. [C] only as a
  representation of Open's m-row return map: tested, #117 FAIL (1.27x warm).
- [N] Baier, "On undetected redundancy in the Burrows-Wheeler transform", CPM 2018, LIPIcs 105:3
  (arXiv:1804.01937); Alanko, Gagie, Navarro, Seelbach Benkner, "Tunneling on Wheeler graphs", DCC 2019
  (arXiv:1811.02457): collapse tunnels (row blocks LF maps in parallel); still n steps to invert. Open's
  strips/bands are the induced form (audit :1149: (1,1) chains = tunnel blocks of whole runs).

### 2.3 RLBWT -> LZ77 (all known routes are Theta(n) LF/Phi steps or polylog-vacuous)
- [N] Policriti, Prezza, "From LZ77 to the run-length encoded Burrows-Wheeler transform, and back",
  CPM 2017, LIPIcs 78:17 (arXiv:1702.01340): RLBWT->LZ77 O(n log r) time, O(r) words; LZ77->RLBWT
  O(n(log r + log z)), O(r+z) words. Here: n log2 r = 1.44e7 dynamic-string ops/block vs 776 us.
- [N] Policriti, Prezza, "LZ77 computation based on the run-length encoded BWT", Algorithmica
  80(7):1986-2011 (2018), doi 10.1007/s00453-017-0327-z: O(n log r) time, O(r log n) bits (from text).
- [N] Nishimoto, Tabei, "Conversion from RLBWT to LZ77", CPM 2019, LIPIcs 128:9:1-9:12
  (arXiv:1902.05224): O(n min{log log n, sqrt(log r / log log r)}) time, O(r) words; output = LZ77 of the
  *reversed* string (natural for LF order). Here: 1.8e6 specialised dynamic-structure ops/block: would
  need < 0.43 ns/op for the whole call, < 0.2 ns/op under the 85.7 ms ceiling.
- [N] Kempa, "Optimal construction of compressed indexes for highly repetitive texts", SODA 2019:
  1344-1357, doi 10.1137/1.9781611975482.82 (arXiv:1712.04886v8): Thm 7.4 RLBWT->LZ77 in
  O(n/log n + r log^9 n + z log^9 n) time, O(n/log_sigma n + r log^8 n) space. Here: 3.0e16. Vacuous.
- Fact for the campaign: no o(n) RLBWT->LZ77, RLBWT->text or RLBWT->SA-sample algorithm was found
  (web search 24 Dec 2026; audit :1120-1124; outside review docs/journal/2026-11-24-algorithm-level/
  external/outside-review.md:177). The conversions *are* traversals: BRIEF s4's obstruction is open.

### 2.4 Kempa-Kociumaka and compressed SA construction
- [C] Kempa SODA 2019 (above): Thm 5.1 SA/ISA support from the RLBWT with parameter tau: O(r + n/tau)
  space, O((n/tau)(log(r tau) + log(n/tau)) + tau^2 r log(r tau)) build, SA O(tau(log r + log(n/tau))),
  ISA O(tau log r); s5.1 samples by n/tau applications of LF^tau from the *sentinel*, then sorts. Thm
  5.2 PLCP from RLBWT O(n/log n + r log^11 n); Thm 4.3 BWT from packed text O(n/log_sigma n + r log^7 n).
  Here: Thm 5.1 minimised at tau = 2 is 2.05e7 ops = 22.8 n. Changed premise already tried: bzip2 has
  no sentinel, so query from the primary row in *time order* with labelled LF^t pieces (origin/
  research/lf-text-anchors@89483dc70a: README.md, THEORY.md sA-B): 0.351 map probes/row + 0.547 n rank
  ops; loses 5.8-10.7x (BRIEF s4 #4007). Tested.
- [N] Kempa, Kociumaka, "Resolution of the Burrows-Wheeler transform conjecture", FOCS 2020:1002-1013;
  Commun. ACM 65(6):91-98 (2022) (arXiv:1910.10631): r = O(z log^2 n); LZ77 -> RLBWT in O(z polylog n).
  Here z ~ 0.33 r: bound slack; wrong direction.
- [N] Kempa, Kociumaka, "String synchronizing sets", STOC 2019 (arXiv:1904.04228): binary BWT in
  O(n/sqrt(log n)); "Breaking the O(n)-barrier in the construction of compressed suffix arrays and suffix
  trees", SODA 2023 (arXiv:2106.12725): CSA/CST in O(n min(1, log sigma/sqrt(log n))). Construction only.
- [N] Kempa, Kociumaka, "Collapsing the hierarchy of compressed data structures: suffix arrays in
  optimal compressed space", FOCS 2023 (arXiv:2308.03635): delta-SA, SA/ISA in O(log^{4+eps} n), built
  in O(delta polylog n) from LZ77. Per byte log^4 n = 1.5e5: vacuous; needs LZ77 first.
- Lower bound: Cotumaccio, "On inverting the Burrows-Wheeler transform", OASIcs 132 (Grossi
  Festschrift) art. 17, doi 10.4230/OASIcs.Grossi.17: Theta(n log n) comparisons (comparison model),
  Theta(n) for polynomial integers. No r-parameterised or cell-probe inversion bound found.

### 2.5 Bidirectional macro schemes, lex-parse, ordered parsings, attractors
- [C] Storer, Szymanski, "Data compression via textual substitution", J. ACM 29(4):928-951 (1982):
  BMS valid iff the source function is acyclic; decode = resolve each position along its chain.
- [C] Navarro, Ochoa, Prezza, "On the approximation ratio of ordered parsings", IEEE Trans. Inf. Theory
  67(2):1008-1026 (2021) (arXiv:1803.09517; LATIN 2018): Thm 7 b <= 2r, its decoder follows the Phi cycle
  from position n copying the last explicit symbol (n steps); Lemma 21 the BWT-induced BMS is a
  lexicographic parse of size 2r; Def. 11 lex-parse; Thm 24 v <= 2r; lex-parse in O(n) from ISA + LCP
  (i.e. from the text); Thm 2 RLSLP of size O(b log(n/b)). Here (s1): v = 0.383 r, 39.2 B/phrase.
  Decode with an *oracle* parse is priced (holes-output.txt C_lz77_oracle: added 15.67 ms pf / 16.52
  direct, net 68.33 / 96.24, left-to-right LZ77); lex sources are bidirectional (35-46% of bytes point
  forward), so a schedule is extra. Changed premise needed: a constructor of lex phrase ends + Phi at
  phrase starts < 85.7 ms = 16.0 ns per lex phrase (23K/block).
  Tested neighbours: #283 twin copies (adjacent rank kept at *every* step, i.e. the BWT-induced 2r-type
  scheme, not the full-LCP lex-parse): exact but short; #3872 places-first scatter: killed.
- [N] Kempa, Prezza, "At the roots of dictionary compression: string attractors", STOC 2018:827-840
  (arXiv:1710.10964): Thm 3.9 T has an attractor of size r; universal access O(gamma tau log_tau(n/gamma))
  words, O(log_tau(n/gamma) + l log sigma / w) per substring. Existence + index; positions are the
  acquisition problem (outside-review.md:169-177: "a run boundary's BWT row is known; its text ... not").

### 2.6 Grammars from BWT runs (RLSLP O(r log(n/r))) and Lyndon grammars
- [N] GNP preprint arXiv:1705.10382 s6.5: locally consistent parsing over the BWT-induced phrases gives
  an RLCFG for T of size O(r log(n/r)), height O(log(n/r)); JACM 2020 s6 applies it to the DLCP (audit
  :1124-1127); NOP Thm 2+7 restate it. Built from phrase text positions (a traversal), never from runs.
  Here: r log2(n/r) = 0.27 n rules before constants > Open's m = 0.127 n visits: even free, expansion is
  not cheaper than the chase. Tested neighbours: #177 grammar-cut emission (acquisition 10x the saving);
  #178 recompression rounds 41x the Rauzy steps. Also from text: Christiansen, Ettienne, Kociumaka,
  Navarro, Prezza, ACM TALG 17(1):8 (2021), RLSLP O(gamma log(n/gamma)). Survey: Navarro, CSUR 54(2):29.
- [N] Lyndon SLP: Tsuruta, Koppl, Nakashima, Inenaga, Bannai, Takeda, arXiv:2004.05309 (from text,
  O(n)); Olbrich, ESA 2025 (arXiv:2504.19123): Lyndon SLP -> RLBWT in O(N), no bound in r (a^{n-1}b);
  Hohlweg, Reutenauer, TCS 307(1):173-178 (2003): Lyndon tree = Cartesian tree of suffix ranks (audit
  :1131-1141). Direction text/grammar -> BWT; the reverse from runs is not in print.

### 2.7 LZ-End and copy decoding
- [C] Kreft, Navarro, "LZ77-like compression with fast random access", DCC 2010:239-248; "On
  compressing and indexing repetitive sequences", TCS 483:115-133 (2013): phrases end at earlier phrase
  ends; any phrase extracted in time proportional to its length; decode = sequential copies.
- [C] Kempa, Kosolobov, "LZ-End parsing in linear time", ESA 2017, LIPIcs 87:53 (from text). Kempa,
  Saha, "An upper bound and linear-space queries on the LZ-End parsing", SODA 2022:2847-2866,
  doi 10.1137/1.9781611977073.111: z_end <= z polylog n (exact exponent unverified today).
  Here: decode with a given parse = the priced C_lz77_oracle body (added 15.67 ms pf, 233 blocks).
  Changed premise: a parse acquired from runs; none exists (same obstruction as 2.3).

### 2.8 Interval exchanges (LF/psi are discrete IETs with r intervals)
- [A] Keane, "Interval exchange transformations", Math. Z. 141:25-31 (1975): i.d.o.c. => minimal;
  cylinders are intervals (a k-mer's rows are one interval). Discrete premise: every orbit is finite, so
  i.d.o.c. never holds and every cut has a connection ("cut orbits", lf-text-anchors THEORY.md sB).
- [A] Rauzy, "Echanges d'intervalles et transformations induites", Acta Arith. 34(4):315-328 (1979)
  = Open's right-end elimination (WordIET.step; Lean Elimination.step_represents). Veech, "Gauss
  measures for transformations on the space of interval exchange maps", Ann. of Math. 115(1):201-242
  (1982). Zorich, "Finite Gauss measure on the space of interval exchange transformations. Lyapunov
  exponents", Ann. Inst. Fourier 46(2):325-370 (1996), doi 10.5802/aif.1517: acceleration = merge
  same-winner steps by division. Tested in Open's kernel: dead-ends.tsv:192 (Zorich arm 91.0 vs 136.1
  Ir/step but 1.27x slower; the step is bound by its dependent link chain): constant-level only.
- [C] Complexity of codings: p(t) <= (k-1)t + 1 for k-IETs, equality under i.d.o.c. (Cornfeld, Fomin,
  Sinai, Ergodic Theory, Springer 1982, as cited by later papers; attribution not settled). Here k = r
  and the bound is loose: level-t pieces |D_t|/n = 0.064 (t=1) .. 0.250 (t=32) (dead-ends.tsv:25), i.e.
  cut orbits merge after a few steps; a mechanism exploiting that must still pay K = |D_t| probes.
- [C] Ferenczi, Zamboni, "Clustering words and interval exchanges", J. Integer Seq. 16, Art. 13.2.1
  (2013): discrete IETs; clustering (BWT perfectly decreasing) <=> IET trajectory; follow-up
  arXiv:2507.17370. Dolce, Hughes, arXiv:2511.22588: degenerate (equal) Rauzy step for standard IETs,
  return words = composed step morphisms (Prop. 4.17, Ex. 6.6) (audit :1073-1079). Only for r ~ sigma.
- [C] Berthe, Delecroix, "Beyond substitutive dynamical systems: S-adic expansions", RIMS Kokyuroku
  Bessatsu B46:81-123 (2014): T = s_1 o ... o s_K(w) from induction; a grammar of size ~K steps. Open's
  tape is this grammar truncated at the thick strips; deeper/other orders tested (#104 Open^d <= 0.5% of m
  coalescence; rauzy-census orders <= 16.7% fewer steps at 6.5-34x/step).
- [N] Compressed orbit iteration: Erickson, Nayyeri 2013 Thm 4.8 (SLP of a normal curve's crossing
  word, O(n^2 log X)); Bell in Eppstein, TheoretiCS 2 art. 10 (2023) Thm 6.12 (iterate an integer IET n
  times in poly(k, log N, log n)) (audit :1080-1096). Polynomial in k = r (r^2 = 4.2e9): vacuous.

### 2.9 Compressed permutations
- [N] Barbay, Navarro, "On compressing permutations and adaptive sorting", TCS 513:109-123 (2013)
  (STACS 2009; arXiv:1108.4408): runs/strict runs, pi and pi^-1 in time ~ entropy of run lengths
  (<= O(log rho)). LF has exactly r strict runs (the RLBWT *is* that encoding); psi has <= sigma ascending
  runs. Here: n queries at O(log r): a walk with a log factor.

### 2.10 Cache-aware, external-memory and parallel inversion; list ranking
- [N] Karkkainen, Puglisi, "Medium-space algorithms for inverse BWT", ESA 2010, LNCS 6346:451-462;
  [C] Karkkainen, Puglisi, "Cache friendly Burrows-Wheeler inversion", CCP 2011:38-42: copy repeats
  from the already-inverted text; 1.03-1.29x on ordinary text; copies found by walking (audit
  :1101-1106). Changed premise: copies found without walking = the open obstruction.
- [N] Karkkainen, Kempa, Puglisi, "Slashing the time for BWT inversion", DCC 2012:99-108, doi
  10.1109/DCC.2012.18: super-alphabet lookups, interleaved chains, Precopy O(sqrt(rn) + n/B) misses
  (= 0.28 n here); pays only at n/r ~ 50-90 (audit :1128-1130); Wikidata n/r = 13.85.
- [N] Ferragina, Gagie, Manzini, "Lightweight data indexing and compression in external memory",
  Algorithmica 63(3):707-730 (2012) (arXiv:0909.4341): scan-based inversion, Theta(n) bits of disk, space x
  passes lower bounds: n-scale. Hayashi, Taura, IEEE BigData 2013: BWT-IS *construction*, not inversion.
- [N] Edwards, Vishkin, "Parallel algorithms for Burrows-Wheeler compression and decompression", TCS
  525:10-22 (2014), doi 10.1016/j.tcs.2013.10.009: decompression in O(log n) depth, O(n) work; last
  stage = list ranking on n rows.
- [A for depth / N for work] List ranking: Cole, Vishkin, Inf. Control 70(1):32-53 (1986); Anderson,
  Miller, Algorithmica 6:859-868 (1991); Reid-Miller, J. Comput. Syst. Sci. 53(3):344-356 (1996); Helman,
  JaJa, ALENEX 1999, LNCS 1619, doi 10.1007/3-540-48518-X_3 (sparse ruling sets). Work >= 2-3 random
  passes over the list = >= the chase; Open's lanes already are a 16-ruler ruling set (docs/journal/
  2026-12-05-algebra-of-computational-structures/pro-prompt-how-much-ranking.md:48). Reduces depth only.

### 2.11 Cyclic/extended BWT, Gessel-Reutenauer, Lyndon/bijective BWT
- [A] Gessel, Reutenauer, "Counting permutations with given cycle structure and descent set", J. Combin.
  Theory A 64(2):189-215 (1993); Crochemore, Desarmenien, Perrin, "A note on the Burrows-Wheeler
  transformation", TCS 332(1-3):567-572 (2005); Mantaci, Restivo, Rosone, Sciortino, "An extension of the
  Burrows-Wheeler transform", TCS 387(3):298-312 (2007): cyclic BWT = standard permutation; cycles =
  primitive necklaces. bzip2 consequence: T = u^k gives k psi-cycles of length n/k: decode n/k steps and
  copy k-1 times (charge the return-to-p test). Tiny prize; correctness obligation. Descent invariant
  q_min = 1 + des(Psi) already tested (docs/journal/2026-11-24-algorithm-level.md:1207).
- [N] Bijective BWT: Gil, Scott, arXiv:1201.3077 (2012); Kufleitner, PSC 2009:65-79; Bannai, Karkkainen,
  Koppl, Piatkowski, CPM 2021, LIPIcs 191:7 (linear-time BBWT and eBWT); "Indexing the bijective BWT",
  CPM 2019, LIPIcs 128:17. Different transform; bzip2's input contract is the standard cyclic BWT.
- [C] Karkkainen, Manzini, Puglisi, "Permuted longest-common-prefix array", CPM 2009, LNCS 5577:181-192:
  PLCP[i] = PLCP[i-1] - 1 unless row ISA[i] is an L-run head (irreducible; sum <= 2 n log n). Cyclic
  captures (plcp_check.py, blocks 1, 311): 0 violations, exactly r irreducible rows, whose lcps sum to
  1.97-2.02 n (naive pair walks ~2n). Lex-parse lengths (s1) are PLCP values; the rule runs in text order.
  Changed premise: row-space irreducible lcps (pair (x-1, x) under psi to the first F-bucket split), << 2n.

## 3. What is not in print (where an invention must live)
1. Any o(n) RLBWT -> text / LZ77 / SA-sample / PLCP route with constants usable at n/r ~ 14.
2. Any construction of an RLSLP, lex-parse coordinates or BMS sources from the run list alone.
3. Endpoint (Rauzy) induction used to invert a general BWT column (audit :1150-1152): Open is the
   prior art; no published size/depth bound of the S-adic grammar of a discrete IET with r ~ 6.5e4.
4. An r- or z-parameterised lower bound on probes/visits for RLBWT inversion (only Cotumaccio's
   comparison-model bound): the rounds/R1/visit-lower-bound lane has no published competitor.

## 4. Decision summary
1. Every published RLBWT->LZ77/text conversion is a Theta(n) LF/Phi traversal with a super-constant
   per-step factor (PP 2017/2018 n log r; NT 2019 n min{loglog n, sqrt(log r/loglog r)}) or is vacuous
   at n/r = 13.85 < log2 n (Kempa 2019 Thm 7.4: r log^9 n = 3e16). BRIEF s4's obstruction is open.
2. Move structures (NT 2021 ... BSZL 2026, O(r) build) still cost >= 1 dependent move per byte;
   repo-measured they lose to Open's chase when interleaved (#42, #117).
3. Oracle census: the BWT-guaranteed lex-parse has v = 0.38 r = 0.21 m ~ 1.08 z phrases (39 B), source
   = row x-1, free in row space; missing are lcp at phrase-start rows and sa[x-1]. A constructor of them
   must cost <= 16 ns/phrase (85.7 ms); sharpest restatement of the open obstruction (+ a bidir schedule).
4. KMP 2009: those lengths are PLCP values fixed by the r irreducible (run-head) lcps (checked, 0
   violations), summing to 2.0 n here; Kempa Thm 5.2 is polylog-vacuous; a row-space method is unpublished.
5. Grammar/attractor/BMS size theorems give existence (O(r log(n/r)) = 0.27 n rules: no saving here);
   IET theory applies (Open = Rauzy; Zorich tested, lost 1.27x); list ranking only cuts depth.
