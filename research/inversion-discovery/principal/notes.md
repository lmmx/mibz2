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
