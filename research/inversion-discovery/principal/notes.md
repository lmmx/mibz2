# Principal notes (running; build-free)

## P1. Where Open's Runs->Output 189 ms goes, per structural unit (par_fused x1, 0.5.35 prices)
construction (pass1 33.4 + arena 8.8 + eliminate 29.4 + seal 9.7 + wire 9.0) = 90.3 ms = 6.0 ns/run;
chase 38.1 = 1.43 ns/visit; spell+check 60.6 (CRC 10.1, stores 3.6 floors) = 1.77 ns/visit overhead.
Destination arithmetic: 268.4 ms route -> 10 GB/s on 10 cores needs ~1.0 ns/B total, i.e. ~58 ms off
the whole route; a ~30% cut of Runs->Output alone reaches it.

## P2. Structural reductions examined in the principal's own derivation (to seed wave 2)
1. Row-space copying is bounded by r. Adjacent-row co-travel under LF = r-index pair chains: exactly r-1
   chains, mean length n/r = 13.85; a decoder copying only from rank-adjacent decoded rows (lex-parse /
   Phi decode) has ~r..2r units, no fewer than Open's m = 1.76r visits, and needs rows at all n times.
   (Consistent with #119 STOP; no new premise there.)
2. pi_R is not a few-piece IET in any single coordinate: bands give ~3.5K translation pieces per block
   in I-coordinates, but the D<->I coordinate change (per-byte queues) has ~one piece per thin run, so
   pi_R has ~r pieces. Its itinerary is therefore not a low-complexity IET coding. (Agrees with #25, #104.)
3. Text-side copies (LZ77, z = n/42.5 = 0.33r) are the only unit count clearly below m, and their cost
   is acquisition: a source text position and a resume row per phrase. In the psi direction rank
   neighbours share exactly the bytes about to be emitted (PSV/NSV = LZ77 source) but resume needs
   psi^l(x_t); in the LF direction a long match converges in rank (gaps contract) so the resume row is
   near the source's resume row, but the exact gap needs rank counts. Open question for wave 2: the
   distribution of the final gap at LF-direction phrase ends (if mostly 1, resume = recorded row +- 1).
4. The LIMIT knee (16) is set by elimination price: rauzy-census results-2 shows join() (word
   materialisation on the tape) is ~50% of a step; LIMIT 2 halves m (26.6M -> 14.1M) and triples steps
   (2.67M -> 9.0M) with lit% unchanged at ~82%. A step whose word work is deferred changes the knee only
   if emission does not pay it back (slp_emit_copy_out KILL: copying from out costs 3.5x copying from
   the L2 tape). Changed premise needed: rule-only steps whose expansion is paid where the bytes are
   written anyway (tile-local settle), not from a 900 KiB out buffer.

## P3. After census-text (map/census-text.md, 233 blocks): consequences
- v (lex parse) = 5,754,608 ~ z (LZ77) = 5,824,154 ~ 0.38 r ~ 0.217 m. The rank-predecessor copy is as
  good as LZ77 here, so "non-adjacent sources" are NOT needed for the phrase count: the obstruction is
  purely resume (row at the phrase end) and length (LCP), not source search.
- Forward (psi) resume has no locality (B3: next rows > 4096 apart in 93.5% of LZ77 phrases).
- Backward (LF) pair chains (derived here): a pair (y-1, y) with L[y-1] = L[y] co-travels under LF with
  constant offset 1 and its LCP grows by 1 per step; the chain ends exactly when the elder row is a run
  TAIL (the younger becomes a run HEAD). In text: a maximal backward copy T[p-J..p) = T[q-J..q), and the
  resume row is LF(run head) = the head's LF base from pass 1 (C[c] + rank at a head is a per-run
  constant). So in the LF direction, resume = per-run constant once the chain-end run is identified;
  the length J = text distance from q to the first run-tail time on the source walk.
  These are exactly Phi phrases (r of them, MEDIAN 1 B, mean 13.85; census A), so in Open's coordinates
  they are twins (#283 STOP). The lex-parse phrases (forward, v ~ 0.38 r) merge ~2.6 Phi phrases each.
- The changed premise worth pricing in wave 2: forward lex phrases = maximal forward matches with the
  rank predecessor; their cut rows are run heads 77% of the time and retained 85.6%. A forward decoder
  that copies a lex phrase still needs isa[t + l]. In the backward direction the same phrase is a
  sequence of ~2.6 Phi chains whose resume rows are per-run constants; the cost is identifying, at each
  chain end, the run (head) reached. That is a "which thin run" lookup per Phi phrase, i.e. ~r lookups:
  no better than Open's m visits unless the run identity rides along with the copied source (the
  source walk's run-tail times and run ids are recorded once and inherited by copies).

## P4. Premise W2-a (rule-only elimination moves the LIMIT knee): REJECTED at the cost-bound stage
Prices (map/prices.md s3, pf): marginal visit 3.38 ns (chase 1.433 + spell 1.73 + wire 0.22); elimination
11.00 ns/step; elim_construct 11.69 ns/strip; seal 11.68 ns/band; long spell ~9.4 ns (0.267 x 60.43 / 1.708M).
Counts from the shipped LIMIT sweep (rauzy-census results-2 s1.1; all arms byte-exact):
  LIMIT 4 vs 16: dm -9.51M (-32.1 ms), dsteps +3.54M, dstrips +1.06M (+12.4), dbands +0.82M (+9.6),
  dlong -0.40M (-3.7). Even with join() removed from every step (step ~5.5 ns: ablat_no_join halves a step)
  and the rule expansion FREE, net = -32.1 + 19.5 + 12.4 + 9.6 - 3.7 = +5.7 ms (worse).
  LIMIT 2 vs 16: dm -12.5M (-42.3), dsteps +6.34M (+34.9 at 5.5 ns), dstrips +1.93M (+22.6), dbands +1.37M
  (+16.0): net +31 ms (worse), expansion still free.
  Decisive: strip construction + sealing alone (11.7 ns each) cost more than the visits they remove; the knee
  is not set by join(). Verdict STOP (scope: Open-shaped retained sets defined by run width; any per-strip
  construction price >= 8 ns). Reopen only with strip+band construction < ~5 ns per strip AND steps < 5 ns.

## P5. Locality duality of repeats (derived; consistent with census-text B3 and census-tour)
Rows sort by RIGHT context. For two occurrences [s, s+l) and [t, t+l) of a repeat (s < t):
- left end: isa[s], isa[t] share >= l bytes of right context -> rank-close (51% adjacent, 75% <= 4);
- right end: isa[s+l], isa[t+l] differ at the first byte -> no rank relation (93.5% > 4096 apart).
Forward (psi) decoding meets the left end at the phrase START: source-finding is local (rank neighbour
already visited = lex/PSV-NSV source), but the RESUME isa[t+l] is at the right end: non-local.
Backward (LF) decoding meets the right end at the phrase START: knowing that a copy begins and where its
source is would need the right-end relation: non-local; its RESUME is at the left end: local (adjacent rows
straddle a run boundary, so LF of the younger row is a per-run constant).
=> Every copy, in either direction, must cross one right end, and crossing it needs ~log2 n bits that no
local run-space quantity supplies. Copy-family cost floor: one non-local rank acquisition per copied repeat.
Prize curve (census-tour S12 scaled to 233; pf prices; skipped visit saves chase 1.433 + spell 1.73 = 3.16 ns,
wiring stays): all LZ77 phrases: ~20.7M skipped visits (65 ms) for 5.8M resumes; phrases >= 64 B: 38.4% of
visits = 10.2M (32 ms) for ~0.56M resumes; >= 256 B: 25.2% = 6.7M (21 ms) for ~0.20M resumes. Long copies
come from out (L2/L3; slp_emit_copy_out KILL measured 3.5x the L2-tape copy), so the >= 64 B prize net of
copies is ~25 ms even with FREE resumes: above the 8.05 ms bar, far below the 69.7 ms 10 GB/s need.

## P6. After census-tour (map/census-tour.md): where Open's visits are
- 43.2% of visits (11.47M) are 1-byte visits inside random identifiers (SHA-1 "hash", statement GUIDs), 5.5% of
  bytes, ~0.6 r of all runs, 65.7% width-1. Text-side copies do not reach them (LZ77 >= 8 B covers 21.5% of their
  bytes). Their floor is one random access per byte: the cycle order of a random string is a random list, so
  list ranking costs >= 1 dependent or batched gather per element; rand_hop_mlp_open_l2 1.15 ns -> 13.2 ms
  x1 floor vs Open's marginal 3.38 ns + construction (~2.5 ns/width-1 run) -> ~67 ms. This is a constant-factor
  lever (literal fast path), not an algorithmic one: rank arithmetic, doubling (Wyllie 44 ns/elem VM) and
  sort-based ranking (sort-floor 12 ns/elem VM) all cost more per element than the chase.
- 38.4% of visits lie wholly inside >= 64 B LZ77 phrases (~0.56M phrase ends): the copy lever, bounded by P5.
- psiR = Q o G: G rigid on 0.6-0.83M band pieces, Q (per-byte queue reorder) rigid only on thin runs; P_k grows
  0.54 m (k=1) -> 0.73 m (k=8). Every composed/power/cylinder scheme in R- or q-coordinates pays >= 14.35M pieces.
- Co-travel at offset d <= 15 only (LIMIT 16), mean d=1 run 5.69 visits: strands switch partners every ~6 visits
  even inside long phrases, and each switch needs the interleaving count (Q), i.e. a rank query.

## P7. Twins v2 (per-run co-travel bookkeeping): REJECTED at the cost bound (2026-12-24)

Changed premise vs DE:283 (per-visit probing): pack a co-travel bit into each link (written in wiring, sequential),
keep a sequential visit log (row, co-bit) and a time[] table so that row x+1, visited after x, copies x's output up
to the first logged break and resumes at log_row[break] + 1. Saving ceiling: twins leave 0.760 of link reads
(DE:283), so <= 0.24 x 26.57M x 3.16 ns = 20.2 ms. Charges: a time[] store for every row that can be a twin
source (co-travel at d=1 is 46% of steps, so >= 0.46 m scattered 4-byte stores; no sheet price, CONDITIONAL
>= 0.5 ns -> >= 6.1 ms), the log (m x 8 B sequential, ~0.0x ns/B), a time[] read + bit-scan + copy per twin copy
(~1.1M copies at 5.69 visits each; >= word_copy_long_exit 14.11 ns on mispredicted ends -> >= 15.5 ms).
Net <= 20.2 - 6.1 - 15.5 = -1.4 ms: below the 8.05 ms bar before any constructor slack. Not sent to a worker.

## P8. Bands by forward simulation of band-start paths (no arena, no Rauzy elimination, no seal) — SURVIVOR

Mechanism. Walk R in row order. At a band start x, simulate x's forward path y_j = psi^j(x) through thick
rows using a small F-piece table (strip images LF(fragment) and maximal LF(R) blocks, F order), tracking the
right margin dr = min over steps of (end of y_j's F-piece - y_j - 1), also the R-component end at j = 0 and the
LF(R)-block end at the last step. Stop at the first j with y_j in LF(R) (w = j + 1). The band is
[x, x + dr] in row space with word F[y_0..y_{w-1}], successor I-start = I(y_{w-1}); wire it exactly as Open
(links[D+i] = code | Q_a[I + i]) and continue at x + dr + 1. Literal bands (x in LF(R)) take no step.
Exactness: rows of one F-piece move rigidly under psi (one translation per piece), so x..x+dr have the same
piece sequence, word and return time, and their final rows are consecutive in LF(R) (G-consecutive); a row
beyond the margin is separated at some step. Primary/periodic: R contains p (thick run split at p, as Open);
periodic blocks follow the R1 Q1 contract. RLE1/CRC downstream unchanged.

Counts (principal/screens/band_sim.py, scan_len.py; oracle sa/isa for counting only):

| block | m | bands (sim) | Open bands | long (sim/Open) | steps sum(w_B-1) | steps/m | Open steps | Open put_bytes | F-pieces |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 47 | 65,112 | 1,307 | 1,314 | 130/130 | 35,858 | 0.551 | 4,335 | 86,822 | 2,338 |
| 120 | 91,587 | 3,464 | 3,464 | 514/514 | 53,891 | 0.588 | 11,488 | 155,374 | 5,608 |
| 194 | 96,509 | 3,229 | 3,230 | 376/376 | 42,755 | 0.443 | 10,833 | 137,391 | - |
| 305 | 102,494 | 3,503 | 3,504 | 399/399 | 50,517 | 0.493 | 10,930 | 143,827 | - |
| 359 | 80,037 | 3,210 | 3,210 | 468/468 | 57,040 | 0.713 | 11,416 | 173,400 | 5,757 |
| 367 | 96,705 | 3,578 | 3,578 | 528/528 | 54,245 | 0.561 | 12,323 | 157,794 | - |

Pooled steps = 0.553 m -> x1 ~14.7M dependent steps (8% of the n - m thick rows), fewer bytes than Open's tape
puts (32.9M x1). The F-piece table is 2.3-5.8K entries per block (L1/L2). Move-structure scan per step (from
the piece holding the fragment start to the piece holding the row): 0 on 72%, 1 on 11-14%, >= 9 on 4.5-8.6%
(mean 1.7-3.7, max 116): needs a balanced split or a 2-level index (z >> 8 -> first piece) to stay branchless.
LIMIT sweep under these prices: lowering LIMIT costs 2.7-4.4 extra steps per visit saved (break-even ~2.2),
so LIMIT 16 stays near-optimal globally; a class-selective rule is untested.

Price (x1 pf, CONDITIONAL on the step price): replaces arena 8.82 + elimination 29.35 + seal 9.67 = 47.84 ms
(Strips->Bands budget 39.79). Steps 14.7M x {1.15 (L2 MLP hop), 1.433 (chase stage)} ns = 16.9-21.1 ms; band
finishes 0.83M x 5.92 (seal floor) = 4.9 ms; F-piece table 0.755M fragments x 7.79 (strip construction floor)
= 5.9 ms -> 27.7-31.9 ms, saving 15.9-20.1 ms (2.0-2.5 bars). Open-side wiring, chase, spell unchanged.
Next: independent adversarial check (R3), and the native lane (harness/src/bin/lane.rs, candidate `fsim`).

## P9. P8 in the native lane: exact, body STOP at VM reject level (2026-12-24)

Source: `harness/src/bin/lane.rs` (Cand `fsim`/`fsim8` piece-index kernel, `mv1/mv8/mv16` 4-cut fragment records,
`ms1/ms8/ms32` move structure with per-piece target + forward scan; `floor_walk`/`floor2` bookkeeping-free step
floors; `stage` subcommand). Build: `cd harness && CARGO_TARGET_DIR=$PWD/target cargo build --release --bin lane`
(mibz2 features `moonshot,ideal-construction`; Open's `construct_capped` time read from
`mibz2::ideal::construction::take_phase_stats().construct_admitted_ns`, paired and alternating per block).

**Exactness.** `lane check corpora/wikidata.bz2 <cand>`: all 233 Open blocks byte-equal to Open's `invert_runs`
and RLE1+CRC-checked, for fsim, fsim8, mv1, mv8, mv16, ms1, ms8, ms32 (also the stage path asserts equality on
round 0 from Open's own 127-cut records).

**Exact native counts (x1, 233 blocks).** bands 827,858 (= Open), long bands 106,866 (= Open), dependent steps
11,244,755 = 0.423 m (the P8 Python estimate 0.553 m was a 6-block extrapolation), word bytes 12,072,613
(steps + bands). Steps through single-target fragments 56.3%; chain compression of single-target runs would
leave 7,827,331 dependent steps (0.696). Unbalanced move-structure target scan: 4.124 pieces per step.

**VM timings (Xeon 2.1 GHz, L1d 48 KiB, L2 2 MiB per core; reject-only).** Open C0 = construct_capped (Pass 1 +
arena + elimination + seal + wiring) 378-547 us/block across runs. Open's replaced share (arena + elimination +
seal) is 54.9% of construction on the cost-map VM stage table (`research/cost-map/results/stage-times-vm.tsv`,
pass1 60.17 / construct 22.29 / elimination 57.58 / seal 19.84 / wiring 21.84 ms) and 53.0% at i9 prices, i.e.
about 205-300 us/block here. fsim B (band discovery only, all-in):

| kernel | lanes | B us/block | ns/step (B/steps) |
|---|---:|---:|---:|
| piece index (idx>>6 + scan) | 1 | 648-690 | 13.4-14.3 |
| piece index | 8 | 342-383 | 7.1-7.9 |
| 4-cut fragment record | 1 / 8 / 16 | 601-661 / 721-853 / 800-816 | 12.4-13.7 / 14.9-17.7 / 16.6-16.9 |
| move structure (target + scan) | 1 / 4-16 / 32 | 486-559 / 799-868 / 898-945 | 10.1-11.6 / 16.6-18.0 / 18.6-19.6 |
| floor2: dependent steps only, branchless 4-window, no tape/records | 4 / 8 / 16 / 32 | 409-412 / 482-498 / 494-507 / 418-424 | 7.9 / 9.3-9.6 / 9.5-9.8 / 8.1-8.2 (per word byte) |

More lanes slow the move-structure kernels: they are mispredict-bound (variable scans, band ends), not
latency-bound.

**Verdict: STOP for the P8 body (VM-rejected, scoped).** The best measured B (342-383 us/block) is 1.35-1.8x
Open's replaced stages on the same VM, and even the bookkeeping-free dependent-step floor (409+ us/block)
exceeds them. Break-even needs <= ~2.7-3.6 ns/step all-in on this VM (<= 6-7.5 cycles at 2.1 GHz): 2.2-2.7x under
the best all-in kernel and about 2.2x under the floor. Structural reason: forward simulation does one dependent
lookup per band-word byte (12.07M), forfeiting the ~4.5x sharing elimination gets from co-travelling band paths
(2.67M node steps). Because psi is a bijection, paths never merge; sharing exists only between parallel
co-travelling paths, and exploiting it is interval processing, i.e. elimination itself. Scope: per-band-start
forward simulation with any per-word-byte dependent lookup (piece index, fragment record or move structure),
LIMIT 16 retained set, Open wiring. Not covered: balanced move structures with fully branchless SIMD-gather
lanes (the only kernel route left; judged implausible at <= 7 cycles/step), and any premise that cuts word-byte
lookups below ~5M without node splitting.

Reusable: the harness (exact P8 constructor, Open-paired stage timer, step floors), the counts above, and the
measured fact that a dependent F-piece step costs >= ~8 ns (17 cycles) on this VM, which prices any future
per-row simulation.

### P9 addendum: VM hop calibration and corrected scope

`lane hop` (pure pointer chase over one random cyclic permutation, K independent lanes; VM Xeon model 207,
AVX-512 present but i9 target is AVX2-only):

| table | K=1 | K=4 | K=8 | K=12 | K=16 | K=32 (ns/hop) |
|---|---:|---:|---:|---:|---:|---:|
| 32 KiB | 3.29-3.49 | 0.79-0.81 | 0.41-0.43 | 0.36-0.41 | 0.40-0.42 | 0.35-0.37 |
| 128 KiB | 5.37-5.56 | 1.35-1.39 | 0.72-0.74 | 0.53-0.68 | 0.47-0.48 | 0.41 |
| 256 KiB | 6.04-6.69 | 1.63-1.84 | 0.84-0.86 | 0.58-0.63 | 0.49-0.50 | 0.42-0.50 |
| 1 MiB | 7.88 | 2.22 | 1.25 | 0.95 | 0.72 | 0.56 |
| 4 MiB | 45.68 | 11.22 | 5.99 | 4.30 | 3.51 | 2.44 |

So the VM's MLP hop at L2 is 0.5-0.9 ns, below the i9 row rand_hop_mlp_open_l2 (1.15/1.33). The P8 floor2 step
(7.9-9.8 ns) is **10-16x the memory-level limit**: the scalar step is instruction-throughput-bound (~30
instructions: piece info, margin, window compares, lane state), which is also why more lanes do not help.

Unbalanced move-structure scan lengths (native, x1): <=0 67.66%, <=1 80.93%, <=2 85.55%, <=3 87.50%, <=7 90.65%,
<=15 93.80%, <=31 96.12%; mean 4.12. A branchless fixed window therefore needs a balanced move structure
(Nishimoto-Tabei style source splitting, margins kept on original piece ends so bands stay Open's), costed
at about 3 cascade rounds of merge + radix sort over ~1.5M starts.

**Corrected scope of the P9 STOP.** STOP for scalar per-word-byte kernels (all measured; VM-rejected).
CONDITIONAL, not refuted: an AVX2 8-lane gather kernel over a balanced move structure. Its i9 ceiling is
about 47.84 - (5.9 piece table + ~4-8 balancing + 12.07M x s + 5 band records) ms, i.e. ~13 ms at s = 1.33
and ~0-8 ms at a realistic s = 2-3 ns (gathers: 7 per 8 lane-steps plus byte extraction). Expected value is
at most about one bar, a constant-factor construction change rather than a structural one. It is parked
behind any structural lead and not taken further in the lane now.

**Campaign-wide price fact.** Allowances of the form "one MLP hop per event" for interval-walk events (tower
pieces, simulation steps, cut propagation) were realised here at 10-16x that hop in scalar code. They need
either a measured SIMD realisation or a 5-15x realisation factor (compare #282's 2.57x loss on mispredicts).
This bears directly on R2 cut-orbit-bands allowances A1/A4 (1.33 ns per compressed event).

### P9.3 Balanced move structure + exact AVX2 gather floor (measured, VM)

- **Balancing** (`Fsim::balance`, Cand `bal1`/`bal8`): every fragment piece's image may hold at most 3 interior
  piece starts; an image with k >= 4 is cut at u_3, u_6, .. and the rounds repeat; sub-pieces keep the
  parent's translation, byte and ORIGINAL end for margins. Exact: `lane check ... bal1` gives 233/233 equal
  to Open and CRC-checked. Pieces 1,272,957 -> 1,355,411 (1.065x); 766 cascade rounds over 233 blocks
  (3.3 per block). After balancing, scans are <= 3 for 100% of steps (<= 2 for 98.49%), so a fixed 4-window
  is exact and branchless. The naive balancer (re-sorting all images every round) costs 191 ms x1 (822
  us/block): an implementation artefact. An L-order merge in round 1 plus incremental cascade handling is
  estimated at about 3-8 ms x1 (not measured).
- **AVX2 floor** (`simd::walk16`, `FLOOR_SIMD=1 lane stage CORPUS R 8 bal`; the harness's only unsafe code,
  bounds asserted before the gathers): 2 x 8 lanes. Per half-step: gathers mend/add/target|byte at the piece
  and ends at target+0..2; unsigned window compare; blend keeps idle and terminal lanes in place; literal
  bands finish in the scalar refill path without entering a lane. It reproduces the scalar kernel's sums
  exactly: margins 25,739,723, successors 52,098,602,939, word bytes 977,553,463 and lookups 12,072,613
  (bands 827,858). **2.82-2.88 ns per lookup, 34.0-34.7 ms x1 (146-149 us/block)**, against Open's arena +
  elimination + seal at about 205-300 us/block on this VM. The realised SIMD interval-walk price is
  therefore about 3.5-6x the pure MLP hop (0.5-0.8 ns), against 10-16x for scalar code.
- **Full P8-SIMD estimate (VM, not yet built).** Floor 34 ms, plus word stores, band-end word copies and band
  records (~+11 ms), plus pieces table 9 ms measured (possibly a Pass-1 by-product as in Open's arena input),
  plus efficient balancing ~3-8 ms: **about 50-65 ms**, against Open's replaced stages at about 48-70 ms on the
  same VM. Break-even to about one bar. Not a structural lever; parked as a ~1-bar CONDITIONAL. Decision
  rule: build the full kernel only if a ranker or check finds a reason to expect pieces to come free from
  Pass 1.
- **Price fact for all interval-walk constructions** (P8, R2 cut-orbit-bands tower events, cut propagation):
  use ~2.85 ns per event (VM, exact AVX2, L1/L2 tables) as the realised price, not one MLP hop. At that price
  the R2 tower's 6.04M events come to ~17 ms before its 12 ms setup and band records, which is about Open's
  construction too. Interval-walk constructions all land near Open's elimination cost.

### P10 Row-order prefix reuse (R3 post-p8-residual), native: exact, count confirmed, scalar body STOP (VM)

Harness candidates (`harness/src/bin/lane.rs`):
- `pr`: P8 + prefix reuse.
- `prbal`: with balanced pieces.
- `prb`: balanced, with each piece's 3-end target window inlined in a 32-byte record (`Mv32`), so one step is ONE
  dependent load plus a branchless 3-compare.
- `prk4`, `prk8`: K interleaved lanes over contiguous component ranges.

All are exact: `lane check CORPUS {pr,prbal,prb,prk4,prk8}` gives 233/233 equal to Open and CRC-checked. The
balanced-window variant needs one extra rule. The reuse test uses ORIGINAL piece ends (margins), so a shifted
restart row can fall in a later sub-piece of the same original piece; one forward scan from the cached piece at
restart fixes it. Without that scan, wiring panics with `q[is..is+h]` out of range at block 1.

**Exact x1 counts (233 blocks, native):**

| quantity | count |
|---|---:|
| own lookups (incl. terminal) | 4,961,365 |
| reused entries | 7,111,248 |
| own + reused | 12,072,613 (= P8's lookups exactly) |
| own / P8 | 0.4110 |
| own non-terminal steps (4,961,365 - 827,858 + 53,228 fully reused) | 4,186,735 = 0.3723 x P8 steps |
| fresh bands | 517,468 (62.5%) |
| fully reused bands | 53,228 (6.4%) |
| bands | 827,858 |

The R3 24-block screen predicted a step ratio of 0.3663, and the native count agrees with it.

**VM timing** (`lane stage CORPUS R K KIND`, paired and alternating with Open's construct_capped C0; B = band
simulation only):

| kernel | B us/blk | B/C0 |
|---|---:|---:|
| P8 bal K=1 (no reuse) | 549-596 | 1.24-1.25 |
| pr | 332-354 | 0.74-0.78 |
| prbal | 284-314 | 0.645-0.67 (linear reuse search 0.685) |
| **prb (incl. 30 us/blk Mv32 build)** | **256-258** | **0.595-0.600** |
| prk K=2 / 4 / 8 | 317-321 / 283-325 / 383-422 | 0.72-0.74 / 0.77-0.79 / 0.90-0.93 |

- Interleaving makes it slower. The kernel is bound by branch mispredicts and per-band work, not latency.
  Callgrind on 12 blocks: the scalar scan loop was the main mispredict source (130K of 236K), and the `prb`
  window removes it. What remains is about one or two mispredicts per band (terminal exit, fresh/reuse,
  band-start piece) plus the tape copy and 5 band pushes, about 25-40 ns per band over 827,858 bands.
- Open's replaced share (arena + elimination + seal) is 0.549 C0, about 236 us/blk here. All-in `prb` is B
  257 + pieces table about 39 (measured, P9) + efficient balancing about 15-35 (estimate), so **311-331 us/blk,
  1.32-1.40x Open's replaced stages: STOP for scalar realisations.** The SIMD form needs per-lane path caches,
  which AVX2 can only write by scatter, plus a scalar refill per band (~828K). Estimate: about 14 ms of lookups
  at 2.84 ns + about 20 ms of refills + caches + 17 ms of pieces and balancing, about 50-55 ms against Open's ~55
  ms. Break-even, parked as CONDITIONAL.
- **Scoped conclusion.** Prefix reuse removes 59% of P8's dependent lookups exactly, but realised cost is
  dominated by per-band handling (the same 827,858 bands Open seals) and branch exits, not lookups. Any
  band-for-band replacement of Open's elimination therefore floors at about Open's per-band cost (~66 ns/band
  VM all-in for Open). To beat it decisively, a construction must emit FEWER bands or batch band records branch-
  free, not just make fewer lookups. This is the same family verdict as P9.3.
- Open's emission walk already runs 4 lanes from 16 tagged rows of the retained cycle (`src/open/lanes.rs`), so
  "parallel list decomposition with sparse anchors" for the chase is already shipped. A new visit-side
  mechanism must change the visit count or the per-visit work, not add MLP.

**P10 addendum: does the VM verdict transfer to the i9's 256 KiB L2?** Cachegrind with I1/D1 32 KiB 8-way and LL =
L2 256 KiB 4-way (i9-10900K-like), `lane check CORPUS prb 12` (12 blocks, Open + prb in one run):

| stage | D1 misses (rd+wr) | L2 misses (rd+wr) |
|---|---:|---:|
| Open elimination + seal (`finish_with`, `induced_out_scratch_flat`) | 262,422 | 65,603 |
| `simulate_prb` | 186,119 | 76,619 |

The window table is 186 KB/block; the naive balancer's sorts show 187,584 L2 misses and are an artefact.
Prefix reuse has no hidden L2 advantage on the i9: about the same number of L2 misses as Open's replaced
construction. The VM-relative STOP transfers. Raw output: scratch cachegrind file (not kept); replay with
`valgrind --tool=cachegrind --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 ./target/release/lane check CORPUS prb 12`.

**P10.2 Decomposing `prb` (VM, measured): emission is cheap, so band control and step latency dominate.**
`prb2` is `prb` with a fixed-buffer path cache, 32-byte chunk word copies into a tape with slack, and pushed records.
It is exact: `lane check CORPUS prb2` gives 233/233 + CRC. Steady rounds, paired with Open C0:

| run | B/C0 |
|---|---:|
| prb2 exact | 0.557-0.558 |
| prb, same session | 0.576-0.583 |
| `PRB_MODE=1` (no tape copy, inexact, timing only) | 0.538-0.545 |
| `PRB_MODE=2` (no tape copy and no band records) | 0.516-0.518 |

So the word copies plus the five band-record stores cost about 0.04 C0, about 17 us/blk or 4 ms x1 on the VM, roughly
5 ns per band. The Mv32 build is 6.2-7.7 ms x1. The simulation loop itself is about 0.45 C0, about 45 ms x1 VM. That is
4.96M own lookups at about 6 ns, latency-bound (one dependent 32-byte load plus three compares), and 828K band starts at
about 15-20 ns: reuse search, restart scan, and mispredicts at the fresh/reuse/terminal exits.

This corrects P10's attribution. The record emission is NOT the floor. The per-band CONTROL (data-dependent exits) and
the serial step latency are. A SIMD form removes the latency (2.84 ns/lookup measured) but keeps a scalar refill per band.
Estimates: without reuse about 34 + 8 + 7 + 4 = 53 ms; with reuse about 14 + 20 + 7 + 4 = 45 ms. Open's replaced stages
are about 55 ms on the same VM. Both stay near break-even, about 1 bar at best: per-band control is the crux.

**P10.3 Native-lane decision after wave 2 (R2 rankers) and R4 construction-lower-bound.**
RANKING-1 nominated streaming-induction (offline fusion of the arena into Pass 1) and cut-orbit-bands (the tower) for
the lane; RANKING-2 nominated none.

The fusion is a constant-factor change inside the shipped Open stages: it is outside this campaign, and it is left
to the typed-hole campaign (W4 implicit-link census).

The tower is not admitted. The decision uses measured and proved prices, not hope:
- R4 construction-lower-bound (model M, all interval-composition constructions of the sealed bands, any order) puts
  the tower at 2.26x Open's compositions: 6.04M compressed events against Open's 2.67M steps.
- The pf saving therefore needs a tower event at <= 0.44 of Open's step price, all-in, plus ~5 ns per band.
- The comparable measured VM prices are P10.2's 6 ns per serial own lookup and 15-20 ns per band start (control, not
  stores). The interleaved lanes measured slower in P10 (prk).
- At the updated V6 budget (35.28) the R2 check's central (38.59) already fails.
Reopen the tower only with a branch-free event core measured at <= ~2 ns/event VM all-in. The R5 band-record-floor /
R3 W3-4 predicated-emission screen is the test for that.

The lane stays idle until a ranker produces a checked margin. That is also what the user's rule asks: "only the top
one or two genuinely viable mechanisms".

**P10.4 Literal-band fast path (native, VM): exact, but literal bands were never the cost.**
`prb3` is `prb2` plus one branch at each band start: if the first balanced piece lands in R, emit the literal band
directly. Its height is min(R-block end, original piece end) - x, and its I-start is x + add. There is no cache and no
reuse search. The fast path fires on exactly 458,991 bands, Open's literal count, and `lane check CORPUS prb3` gives
233/233 + CRC.

| quantity | prb3 | prb2 |
|---|---:|---:|
| B/C0, steady rounds | 0.542-0.556 | 0.556-0.568 |
| own lookups | 5,006,510 | 4,961,365 |
| non-literal fresh bands | 103,622 | - |

The fast path saves only about 0.015 C0, roughly 1.5 ms x1 on the VM. Own lookups rise by 45K because the cache is
bypassed.

Decomposition, about 185 us/blk:

| part | us/blk |
|---|---:|
| Mv32 build | ~30 |
| literal path (1,970 bands/blk) | ~12 |
| non-literal own lookups (4.55M x1 = 19.5K/blk, ~6 ns serial each) | ~117 |
| non-literal band control (1,584 bands/blk, ~15 ns) | ~24 |

So the forward family's simulation is bound by serial dependent walk steps on non-literal paths. Literal bands and
emission are already cheap.

The family's remaining levers:
- (a) Precompose forward-nesting chains. word-dag FT: 2.37M searches against 4.55M non-literal own lookups, worth
  at most ~55 us/blk before the chain build.
- (b) The fixed costs: pieces ~39, balancing 15-35 (estimated) and Mv32 ~30 us/blk, about 0.25-0.3 C0. Optimised to
  ~5 ns per piece, they are about 20-30 us/blk.

Both together give about 0.44 C0 against Open's replaced 0.549, roughly 0.8x, i.e. ~1 bar at most. That matches the
R4 rankers' and simd-realisation's "~1 bar at best". Without both, the VM all-in is >= ~1.1-1.3x Open's replaced
share.

Verdict: the forward-simulation family is capped at about 1 bar (scoped: scalar, VM-calibrated). It is not admitted
for further lane work unless a ranker wants that bar. Replay: `lane stage CORPUS 3 1 prb3` and `lane check CORPUS
prb3`.

## P11 (2026-12-24 ~19:05Z): synthesis after waves 1-2 and R4/R5 partials; lane rule for the SIMD survivor

1. **Where Open's visits come from.** R holds every row in an L-run of width <= 16, so Open walks byte by byte not
   only through novel text but also through every substring repeated 2-16 times (pairs are width-2 runs). Literal
   visits are 0.81 m, about 1.42 r. LZ77 has 0.385 r phrases (R1 sadic-grammar census).
   - In-frame copies of those visits are capped. Per the R1 cylinder-copies check, the implementable adaptive source
     set copies 0.267 m visits at a 19.70 ms ceiling, and fails at zero registration cost.
   - Allsup's paired returns reach 0.16 outer visits per run, but its build costs 32x Open's. R7
     pair-quotient-induction asks the unanswered question: can the pair quotient shrink the induction instead?
2. **F2 still needs rows for its literals.** A copy parse with z phrases still needs the BWT row of about z text
   positions to read its literal bytes from L. F2's acquisition obstacle is therefore an ISA-sampling problem, about
   0.385 r anchors without a walk. R7 cycle-certificate, segment-stitch-delivery and run-signature-sources take its
   three side obstacles. The R7 ranker reports the binding one.
3. **Count levers multiply price levers.**

   | lever | count slack |
   |---|---|
   | construction compositions (d_SS) | 2.9x |
   | visits (in-frame copies) | <= 0.27 m |
   | Pass 1 (stale price) | 33.41 vs 21.86 bottom-up |

   Each is worth about 1-3 bars alone. Together they relax F1's per-event requirement from 1.14x the i9 floors to
   roughly 1.5x (today 1.81x). The R6 ranker's structure x floors frontier is the place to check this. It is the
   only quantitative route to 10 GB/s that the closures leave inside the model.
4. **Lane rule for the strongest construction survivor (P10-SIMD K-T16, R5: 0.9-1.6 bars on the i9).**
   - The kill line is all-in <= 0.457 C0 on the VM, by paired ratio. This is the same line as FT's:
     0.549 x 39.79 / 47.84.
   - Rough principal estimate per block: own lookups 117 -> ~35 us at SIMD throughput, refill about 3.55K bands x
     15-20 ns = 53-71 us, fixed costs 94 us (25 if optimised). That gives about 0.29-0.44 C0, inside the kill line
     only if the per-lane path caches of prefix reuse need no scatter.
   - The lane is admitted only if the R5 or R3 ranker picks it. Otherwise it stays idle.

## P11.1 (2026-12-24 ~19:40Z): prefix-reuse scatter in P10-SIMD resolved; family does not earn V6 (MODELED)
Full record and replay: `principal/p11-scatter/README.md`.
- **The scatter is avoidable, exactly.** Reuse needs only the prefix-min staircase:
  - 0.0666 strict drops per own lookup;
  - max depth 11;
  - restart = the lowest staircase point below g; for an unclipped successor the restart row is the next original
    piece start.
- **Drop log.** Each group-step makes unconditional contiguous stores of (dr, i|o) plus a drop-mask byte; the
  refill decodes with pext/lzcnt. This reproduces P10's reuse with 0 fallbacks, at ~0.038 ns per lane-step plus
  ~1 ns per non-literal band, against the R5-A2 scatter allowance of 0.25 ns per own lookup.
- **Exactness.** Bands are identical to P10 and to block-costs.tsv on 24 fresh blocks (12 fit, 12 held-out).
- **Independent recount of paid lane-steps.** K16 W2 X=256 is 1.350, not the checker's 1.228 (its cache
  persistence across lane-distributed units is unrealisable). K8 W2 X=512 is 1.150. A new guided chunking that uses
  only remaining rows reaches 1.114 at K8 W2. K16 is drain-bound on two-block groups.
- **Modeled ledger at the frozen V6 budget (35.28).**

  | pairing | central ms | bars |
  |---|---:|---:|
  | K-T16 at M | 36.66 | 0.83 |
  | K-T8 at R, guided | 35.59 | 0.96 |
  | F tier only (core fully hidden) | 32.3-34.0 | earns |
  | P9.3 walk realisation | 39.9-43.3 | 0.00-0.42 |

- **Verdict: NOT earned at consistent static prices**, so it is not admitted to the native harness and the VM kill
  test is not run (reject-only, and the model already misses). The binding terms are band control 8.4, fixed 11.16
  and records 4.14 (~24 ms of non-walk terms), plus the lane-step realisation. Removing the scatter (~1.1-1.4 ms)
  does not change the sign.
- **Modeled vs measured.** Every figure above is modeled CPU at i9 prices; no whole-call throughput was measured.
- **P11.1 addendum: measured gather-free K-T16 floor (VM).** `simd::kt16`, run with `FLOOR_KT=1`, is exact on all
  233 blocks with the same sums as walk16.
  - Price: 1.99-2.08 ns/lookup (2.07-2.16 per lane-step), against 2.70-2.79 for the gather floor in the same run.
  - Projected body at the consistent K16 pairing: sub-span 109-111 us/blk (R5 kill line 108); all-in 0.47-0.53 C0
    (earn line <= 0.405).
  - Verdict: forward band family **STOP at the bar** (rejected on a measured floor plus measured components; not
    built as a body).
  - Reopen: band control <= ~6 ns/band all-in, with a K16 schedule factor <= 1.15.

## P11.2 (2026-12-24 ~21:20Z): realised F2 consumer K measured natively (VM, reject-only)
Full record and replay: `principal/p11-consumer/README.md`.
- **Input.** Greedy LZ77 records with most-recent sources: z = 5,824,154. They are an oracle input; only the
  consumer is priced.
- **Consumers.** Three standard safe-Rust wildcopy decoders, plus mibz2's rle/crc kernels. Exact on all 233 blocks
  against Open and CRC.
- **Measured.** 22.6-24.5 cycles per record at the best rounds; consumer / Open invert_runs = 0.229-0.256 when
  interleaved.
- **i9 transfer.** By cycles at 4.881 GHz, plus an L3 penalty for the 655,644 sources beyond 256 KiB: K =
  42.0-47.3 ms. By the Open ratio (biased upward): 52.8-58.6 ms.
- **Verdict.** K is above R7's 38.6 kill line even at the most favourable corner, so the last F2 window is closed at
  measured realisation, scoped to standard consumers.
  - Reopen: a consumer at <= 19.7 cycles per record (-13-20%), or a fused settle below 13 ms.
  - A_10 = 60.6-77.2 ms.
- These are modelled CPU prices from a VM measurement, not whole-call throughput.

## P12 (2026-12-24 ~21:40Z): closure map after R1-R8, P11.1 and P11.2 (resume from here)
Units: x1 ms pf at i9 prices, unless marked VM. The 10 GB/s cap for Runs->Output is 119.16, so Open (188.90) needs
a 69.74 saving. The bar is 8.05.

| route / frame | state | decisive evidence |
|---|---|---|
| Strips->Bands, any constructor | **cannot reach 10 GB/s** (replaced 47.84 / 43.33 at V6 < 69.74) | hole budget; R4 construction-lower-bound (model M: >= d_2 = 1.83M compositions; d_SS ~0.91M with free tags) |
| forward band family (P8/P10/FT/tower/K-T SIMD) | **STOP at the bar** (0.19-0.77 bar) | P9, P10.2-P10.4 VM; P11.1 measured gather-free K-T16 floor 1.99-2.08 ns/lookup, exact; projected body > kill line |
| Links->Output (any link-array decoder) | **closed at 10 GB/s** by probe count x price (17.80 > 15.27 room) | R8 link-decoder-residency + check; the residency law is false |
| Tour->Output | no 10 GB/s cap exists in the frame | OPL frame ladder |
| F1: Open's event shape near i9 floors | **open only as constant factors.** The uniform realised/floor ratio needed is 1.141 (Open's counts), 1.170 (T1 attained counts) or 1.289 (T2, with the unattained d_SS bound) | R6 RANKING frontier; spell_settle binds alone up to T2 (7.45 cycles/visit needed vs 11.1 today) |
| F2: copy parse from runs | **closed at measured realisation** in every enumerated class | R5 parse-vs-ranks (B2 >= r-1 selects, Lean); R7 RANKING N1 (source side); R8 intra-block-chains (realisable select 2.76 > 2.5); P11.2 consumer K measured 42.0-47.3 (> 38.6 kill line); R7 cycle-certificate contract (orbit-local facts or class H >= r-1 events) |
| F2 residual: row-sparse decoders (rows only at ~z phrase starts) | **open, formally.** They need 6.0M non-walk resume acquisitions at <= ~10 ns, and none is known | R10 resume-acquisition-bound (running) |
| F2-lite: only phrases >= 64 B copied inside Open's frame | open; budget <= 20.2 ns/phrase at floors for 582K phrases | R9 f2-lite-in-frame (running) |
| F3 grammars (RLSLP, CDAWG, induction, recompression) | STOP, or contained in F2 | R4 envelope as corrected by R6 completeness-audit |
| F4 per-byte traversal, order-free output, late permutation, distribution passes | STOP | R4 envelope, R6 completeness-audit (F4' >= 440 ms) |
| hybrids (regions routed to different decoders) | STOP, menu-scoped | R6 hybrid-regions |
| exactness certificate without a walk | IMPOSSIBILITY at 1-3 ms in classes A/E/S/V/H; contract C is free | R7 cycle-certificate |

Live sub-bar levers, none admitted (skeptical centrals; R7 RANKING N3):
- forward family 3.87;
- qfree A2 2.10 (Open-internal, typed-hole handoff);
- C-thin forest DP 3.40;
- identifier-core D2 2.18.
Together they come to about 9.65 ms after the overlap haircut, 13.8% of the 10 GB/s need.

Measured facts this campaign added (VM, exact on 233/233):
- the P9.3 gather floor: 2.70-2.85 ns/lookup;
- the P11.1 gather-free K-T16 floor: 1.99-2.08 ns/lookup;
- the P10.2 serial walk: ~6 ns/step, plus 15-20 ns per band start of control;
- the P11.2 LZ77 consumer: 22.6-24.5 cycles/record.
Every interval-walk or select price used in a ledger should be at or above the K-T16 floor.

What would change the map (each item is a genuinely changed premise):
- a non-walk resume rule (R10);
- a long-phrase acquisition <= 20.2 ns/phrase that needs no per-row registration (R9 W7-1);
- an attained composition order near d_SS at <= +4.9 ns/step (R9 W7-2);
- a spelling count reduction toward 7.45 cycles/visit (R9 W7-3);
- an LZ consumer <= 19.7 cycles/record (P11.2 reopen);
- the K-T16 forward family with band control <= ~6 ns and a K16 schedule factor <= 1.15 (P11.1 reopen).

## P12 addendum (2026-12-24 ~21:55Z): R9 arrivals, frontier corrections
- **T2 is unattained.** No exact composition order goes below d_2. The right-end family has SS >= puts (B1, scoped).
  The frontier's attainable rho is therefore T1 = 1.170: every stage would have to run within 1.17x its i9 floor.
  The bar beyond B1 would need SS <= ~1.30 d_SS at a selection cost of <= ~3 ns/event; known online orders cost
  160-831 ns/step.
- **spell_settle still binds alone at T1.** Count levers inside visit-wise emission save at most 2.69 ms, which
  does not reach T2's 7.45 cycles/visit. The STOP hinges on the settle price: it flips if settle reaches
  <= 0.0664 ns/B at H rows (0.0544 ns/B at PMU).
  - Cross-reference: P11.2 measured mibz2's separate rle::unrle + crc::crc32 at 0.33-0.37 cycles/B on the VM, i.e.
    0.068-0.076 ns/B at 4.881 GHz. That is within 3-15% of the H-row threshold, before fusing or pulling RLE1 off
    the per-byte path. It is a VM cycle transfer, not an i9 measurement. Typed-hole handoff (a).
- **F2-lite CER is exact by construction** (Lean, class C) but is a value non-earn (0.65-0.87 bar at sheet).
  Typed-hole handoff: a native A/B of Open's chase with branchless twin tracking, needing <= 0.083 ns per chased
  visit.
- **Typed-hole handoffs collected from the campaign**, all Open-internal and none a structural route:
  - settle <= 0.0664 ns/B;
  - CER tracking tau <= 0.083 ns;
  - IH literal fold 0.19-0.25 bar;
  - qfree A2 2.10 ms;
  - C-thin forest DP 3.40;
  - identifier-core D2 2.18;
  - forward K-T16 family 3.87 (band control <= ~6 ns, K16 schedule factor <= 1.15).
