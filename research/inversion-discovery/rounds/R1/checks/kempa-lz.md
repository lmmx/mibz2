# Check: kempa-lz (R1): adversarial review of its STOP
Status: COMPLETE (2026-12-24). Checker verdict: **STOP UPHELD at admissible prices, with a narrower scope.** One
supporting argument is wrong for decoding (the lanes refutation), and the L2-gated scenario has to be repriced.
Candidate file: rounds/R1/kempa-lz.md; scripts: rounds/R1/kempa-lz/. Build-free; arithmetic only, on its K233 tables.

## 1. Recomputed counts (from K233-fit.tsv + K233-held.tsv, 233 blocks; reproduced exactly)
n 209,697,662, r 15,141,602. K_tau/n: .0881 .1088 .1266 .1422 .1703 .1957 .2390 .2776 for tau 2 4 6 8 12 16 24 32.
Decode floor min_tau (K+n/tau)/n = 0.2536 at tau 12. F1 min (KT + n/tau + z(tau-1)/2)/n = 0.3623 at tau 6, giving break-even
1.097 ns/probe direct. Both are correct. K_1 = r, consistent with BRIEF.

## 2. F1 (phrase-start ranks): sound, with a small slack
The residual term z(tau-1)/2 assumes forward-only residuals. With the nearer sample in either direction (LF single
steps for backward residuals use the base r-run map), the term is about z*tau/4. That moves the minimum to 0.3219 n at
tau 8, so break-even rises to 1.234 ns/probe. This is still below L2-MLP 1.33, and the structure does not fit L2 (it
sits at the L3-MLP price of 4.45). F1 STOP holds.

## 3. F2 (decode): the lanes refutation does not hold for decoding
The lanes lemma (Lanes.lean) is right about *samples*: residue-blind Psi^tau lanes give 0 samples. A decoder does
not need samples, though; it needs contiguous text segments that can be stitched together.
**Counter-mechanism ("mark-offset lanes"):** choose |M| arbitrary rows per block as marks (p is one of them). Refine
the labelled Psi^tau pieces so that any x where psi^k(x) is a mark for some 1 <= k < tau becomes a singleton piece
carrying the offset k. Each mark adds at most 2 cuts per k, so the extra cuts are <= 2 tau |M|. They are found by
tau LF steps from each mark. Both costs are negligible for |M| ~ 64-256 per block. A lane starts at a mark,
walks Psi^tau and emits tau-byte words. It stops exactly at the next mark in cycle order and records its segment
length and its end mark. A prefix sum over the M segments, chained from p's lane, gives the offsets. Lane buffers
are then relocated (about n bytes at 0.017 ns/B, about 3.6 ms). In a periodic block, each lane stops on its own
cycle, and only p's chain is emitted k times (or the block goes to the fallback). So an MLP walk within one block is
admissible. The ">= 3-way cross-block interleave" conditional is not needed, and the lanes lemma does not refute
OPT-style MLP for decoding.

What this changes in the pricing (floors 3.56 + 14.50 included; base and words added where stated):
- Walk at L3-MLP 4.45, discovery by streaming at 2.90 (now admissible rather than conditional): min 195.4 ms at
  tau 16, *before* base and labels. The kempa-lz MLP figure of 236.6 becomes admissible. It still FAILS (bar 180.85).
- L2-gated scenario repriced with an MLP walk: tau 4, entropy-coded WS 236 KiB, discovery 1.33, walk 1.33,
  floors only = 118.1 ms; with base 13.0 and words of about 27 ms, about 158 ms, which **would PASS 180.85**
  (it stays above the 10 GB/s cap of 119.16). That scenario rests only on the labelled conditional "entropy-coded
  structure with FREE decoding fits L2". Break-even is <= 1.76 ns per walk step *including* compressed rank/select
  decoding, against 1.33 for one bare L2-MLP hop. A near-entropy cut bitmap plus piece records needs >= 2-3 dependent
  L2 accesses per step (about 4 ns). The plain layout at tau 4 (349 KiB) goes to L3 and costs >= 233 ms for the walk
  alone. The scenario therefore fails at realistic prices, but **this, not the lanes lemma, is the binding reason**,
  and the margin is a factor of about 2 in the per-step price, not an order of magnitude.

## 4. Remaining objections, checked
- Discovery K_tau >= 0.088 n at >= 2.90/cut by streaming is an unavoidable floor for a materialised fixed power:
  agreed. Computing Psi^tau on the fly instead costs n single steps, which is no better than Open.
- The V4 sync-set STOP rests on acquisition (d_2tau boundaries). It is plausible and not re-derived here.
- The reopen conditions (multiple toeholds, induced map, high n/r) are honest. Condition (i), "several rows of known
  time", should be widened: for decoding, rows of *unknown* time suffice when they are marks.

## Verdict
STOP upheld for F1 (any admissible price) and for F2 at admissible prices. Its scope statement is corrected: the
fixed-power decode is not limited by the dependent chain, because mark-offset lanes give admissible MLP. It is limited
by K_tau discovery plus the per-step price of a structure that does not fit L2. Corrected best admissible F2 body:
236.6 ms pf (MLP, tau 16, now admissible). The one sub-bar configuration needs an L2-resident Psi^4 at <= 1.76 ns per
step including decoding. That is a narrow, pricable open point, not a covered one.
