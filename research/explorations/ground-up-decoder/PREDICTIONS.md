# Pre-registered predictions (written before ledger.py and census3.py were run)

Frozen 2026-12-22, before any of the numbers below were computed. Exploratory, VM only, no timings.

Setting: three designs proposed in the journal entry 2026-12-22-ground-up-decoder.md.
A = destination-first run-space tour (LF counters + move structure, no constructor);
B = anchor-first lanes (lane boundaries read off the F staircase, record order learned last);
C = inverse, RLE1 and CRC as one computation.

P1  ledger.py (counts_x1 x atlas_primitives ns_10t) reproduces the measured 10-thread CPU
    of the eight stages within +-10 % (about 250-275 ms per x1 pass; measured 267).
P2  Design A costs at least 2x the constructor it deletes even if every hop is priced as an L1 hit
    (n hops x 0.67 ns vs pass1-strip + induction + wiring).
P3  Design B's gain is bounded by the chase headroom m x (L2 hop - L1 hop) <= 8 % of CPU, and the
    anchors it supplies are already free, so the realisable gain is under 2 %.
P4  Design C's gain is bounded by settle minus the CRC-only floor, under 4.5 % of CPU.
P5  Census (10 benchmark blocks + 8 distinct-prefix blocks): in the LF move structure at least 5 % of
    output intervals have fan-in >= 4 (balancing needed) and the maximum fan-in exceeds 100.
P6  Census: for at least 90 % of blocks some F bucket has 64..4096 rows (usable anchors); for 100 % of
    the single-cycle blocks the anchor permutation is one cycle.
P7  Second-level census (already run): pieces wider than 16 hold under 1 % of retained rows.
Decision rule: a design survives only if its best-case bound exceeds 10 % of full-decode CPU AND its
extra cost does not exceed the work it deletes. Otherwise it is recorded as killed with the bound.
