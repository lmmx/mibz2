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
