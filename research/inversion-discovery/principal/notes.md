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
