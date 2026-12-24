# Check: phrase-end-ranks (R1): adversarial review of the STOP

Status: COMPLETE. Verdict: **STOP SOUND (scoped). Downgrade the direct-mode bar exclusion to "weak/conditional".**

## What was rechecked
- Raw counts: pe12.jsonl + pe12b.jsonl sum to n 21,599,718, z 621,127, m 2,857,149, r 1,622,291 (24 blocks).
  The forced count 706,275 + 687,324 = 1,393,599 scales by kz 9.377 to 13.07M. That is 0.86 r, consistent with
  "about one forced select per maximal run". walk_cross_2sided equals its rebuilt check (6,026,332).
- Prices (map/prices.md:89-91, 10T column): L1 MLP 0.67, L2 MLP 1.33 (32-256 KiB), L3 MLP 4.45. Check:
  13.07M x 1.33 = 17.4 ms and 13.07M x 4.45 = 58.2 ms. The 10 GB/s ceiling is 28.92 - 17.85 = 11.07 ms pf.
  Both are reproduced.
- Lemma G, G2 and X are elementary. Psi is order-preserving within an F bucket, and a head inside a shared run
  is a contradiction. The proofs are correct. X gives min(H_in, T_in) per copy over BOTH source directions, so the
  bound holds for any source occurrence, given the parse.

## Soundness by claim
1. **10 GB/s, pf (decisive): sound.** Forced selects at the L2 price (17.4 ms) exceed 11.07 by 1.57x. L2 is
   already generous: per-block run/select structures are >= 260 KB, which is the L3 regime (58.2 ms). The only
   escape is the L1 price (8.8 ms). That needs a select working set <= 32 KiB per block. Even an Elias-Fano run
   table (~2.5 B/run x 65K runs, about 160 KB) misses that by 5x. Batching or sorting the selects to gain locality
   is blocked because each crossing's query depends on the previous gap (G2 and Claim D). The IPC-stream
   alternative still exceeds 11.07 at a minimal 2.5 B/row: reads over n plus writes over >= W_src (0.625 n) give
   >= 14.5 ms, even at the hot chunk price. Chase-including constructors are >= 38.1 ms. **Exclusion holds.**
2. **Bar, pf 58.10: sound.** Every chase-free F1 variant is at or above 60.4 before tables or (S, Len) are
   charged. The thinnest margin (+2.3) already gives away detection, (S, Len) and tables, and uses STOP
   navigation.
3. **Bar, direct 83.32: weak.** F1a FULL is 94.2, a +10.9 ms (13%) margin. That margin rests entirely on
   26.0 ms of psi/LF move tables at a labelled analog price (0.86 ns/run, pass1_thin_run). It also rests on
   residency or MLP contradictions for IPC (63.3), which come from the cost model, not a proof. Halve the table
   charge (Open's pass1 already does per-run rank/offset work that a LF move table could share) and F1a FULL
   drops to about 81 ms: under the bar. The inventor's own allowances (free detection, oracle (S, Len) at one L2
   access) cut the other way, toward exclusion, and no mechanism exists for them. So the direct conclusion is
   "no known mechanism", not "excluded". Record it as conditional.
4. **Scope limit (stated, but it matters).** Forced crossings are counted on the greedy LZ77 parse plus the
   F1b/F1c parses, not over all parses. No proof shows that a parse which skews H_in vs T_in per copy cannot halve
   sum min(H_in, T_in). Getting under 11.07 would need forced <= 8.3M = 0.55 r (a 36% cut). Every run head lies
   inside or at the end of some phrase, so the head total is fixed. Only the per-copy min can move. This is
   plausible-unlikely; it is not proven.
5. **Lemma K (F2)** bounds left-context identification procedures only. That is correctly scoped.

## Changed premises that escape (not refuted by this STOP)
- A decoder that never needs ranks: an LZ77 parse in TEXT coordinates (sources as times) obtained directly from
  runs (kempa-lz lane). Ranks are then irrelevant. Their W_src bound applies only if that schedule navigates
  rows; the inventor already flags this.
- The REDUCTION residual (S, Len) <= 20.0 pf / 40.7 direct given the full chase. It is correctly left open and
  closed for 10 GB/s (38.1 > 11.07).
- A parse optimised against min(H_in, T_in) (point 4). This is cheap to test: a greedy over source-occurrence
  choice per phrase on the 24 blocks.

## Strongest objection
The 10 GB/s exclusion is a cost-model bound: one data-dependent select per forced crossing, measured on the
LZ77 parse. It is not information-theoretic. The direct-mode bar exclusion depends on a 26 ms analog table
charge with a 10.9 ms margin.
