# R8 check: link-decoder-residency (independent adversarial check)

Status: FINAL (2026-12-24). Build-free. Scripts and raw outputs: `checks/link-decoder-residency/`
(`chk.py` -> `chk.jsonl`, `chk_big.jsonl`; `ledger.py` -> `ledger.out`; `x1.py` -> `x1.out`).
Fresh blocks, none in the candidate's 16 or the R5 ranker set: fit 7 30 165 40; held-out 229 248 278 389
(m_b 87.9K-221.1K; 4 below the median, 4 in the top 14). sa is used only for the time order (counting).

**Verdict: STOP CONFIRMED (scoped IMPOSSIBILITY holds), and the W6-3 residency law is false.**
Two labelling corrections are given below; neither changes the verdict.

## Decisive count (recomputed)
- m x1 = 26,567,581: the sum of column m over the 233 is_open rows of block-costs.tsv (matches prices.md s1).
- Links->Output = chase 38.073 + spell+check 60.585 = 98.66 (holes-output par_fused). The body has to contain CRC
  and stores, so room = 28.92 - 10.09 - 3.56 = **15.27 ms** = 0.5748 ns/row. The subtraction is not double
  counting: holes-output part2_links_output lists both as floors of this hole.
- Zero-miss probe floor: m x 0.67 (rand_hop_mlp_open_l1, 10T, i9p:4954) = **17.80 ms**, margin -2.53.
  - At the same row's 1T price, 0.60, it is 15.94 (-0.67). So the closure does not depend on the 1T/10T choice
    for this primitive.
  - The only cheaper cited probe is chase_k4 0.450 (1T catalogue, s5). That gives 11.96 ms, leaving +3.31. Scaled
    to 10T by the mlp row's own factor 0.67/0.60 it is 0.5025, giving 13.35 and leaving +1.92.
- The P11 addendum (gather-free 16-lane interval walk, 1.99-2.16 ns per lookup VM) costs more than 0.67. It
  provides no cheaper probe, so it reopens nothing.

## CA-k4 escape (independent simulation)
Model: Belady OPT, fully associative 32 KiB / 256 KiB. D-rank explicit layouts. K = 4 interleaved equal tour
segments, which is the schedule consistent with chase_k4's 4 chains. Values are interpolated in m_b and
m-weighted over all 233 blocks (x1.out).

| layout | x1 f1 / f2 per probe | CA-k4 + CAL + OPT body | margin vs 15.27 |
|---|---|---:|---:|
| 2 B | 0.379 / 0.043 | 17.33 ms (f2 = 0: 15.78) | -2.06 (-0.51) |
| 1 B | 0.241 / 0.016 | 14.95 ms | +0.32, i.e. decode <= 0.012 ns/row |

- The 2 B result agrees with the candidate's 12-lane line (-2.81). One lane or 4 lanes lowers f1 against 12 lanes
  (chk.jsonl: K1 0.29-0.45, K4 0.32-0.51, K12 0.41-0.56) but does not reopen the line.
- The 1 B / 0.5 B forms pass residency only under OPT + CAL, and they leave <= 0.012 ns/row (1 B) or
  ~0.05-0.11 ns/row (0.5 B, small blocks) for decode.
  - Any successor narrower than 16 bits (min m_b 65,112) needs a base or a select per step. That is at least one
    uop (0.039-0.051) or pdep (0.443).
  - It is therefore closed by decode, as claimed.
- f1 grows strongly with m_b: 0.32-0.35 on blocks under 100K, 0.45-0.51 on blocks over 194K. The small-block lines
  at K4 are at margin about 0 (+0.04 ms with f2 = 0 and FENCE0) and only close by one fence uop. The closure is
  therefore an x1 (large-block-weighted) statement, not a per-block one.

## R2 law falsity
At 1 B/row every table fits L2 (max m_b 231,600 B < 256 KiB). Misses are then compulsory:
m / (64 r) = **0.0274 per maximal run**, analytically equal to the candidate's EF x1 0.027. This confirms that
capacity implies no per-run >= 1 law.

## Objections (none overturn the verdict)
1. **(strongest) The floor is a price-convention floor, not a physical bound.** 0.67 is the realised price of
   Open's 8-lane L1 kernel, not a load-throughput limit (2 loads per cycle would be about 0.1 ns).
   - A purpose-built multi-chain probe kernel that gets below about 0.575 ns/row at 10T, plus misses, would
     reopen the line.
   - No cited row supports such a kernel. Under the campaign convention, VM timings can only reject, and the
     measured VM walk is 2 ns.
   - The STOP is sound in scope. A future cheaper measured chase row, below about 0.50 ns at 10T including misses,
     is the named changed premise that would reopen it.
2. **Partial readers.** The partial-reader exclusion ("readers of fewer than m links ... closed separately by R5
   frame L") overstates its citation.
   - Frame L's B2 counts gap-arithmetic selects from Runs. With Links as input, successors are stored and need no
     selects, so frame L does not transfer as stated.
   - The scope already lists partial readers as "not covered", so the verdict stands. The wording should read
     "not covered; frame L does not transfer directly".
   - No concrete partial reader was found: without the link of row x, the output position of x's word is unknown.
3. **Criterion inconsistency.** The text's per-probe criterion "f1 <= 0.142" is inconsistent with the ledger's CAL
   pricing, under which the raw f1 allowed is <= 0.328.
   - The ledger lines themselves are computed consistently and close.
   - Correct the prose to say that the 1 B and 0.5 B layouts pass residency under CAL + OPT and are closed by
     decode.

## Verdict
STOP CONFIRMED. The decisive cost is 17.80 ms x1, against a room of 15.27 ms. Exactness is unaffected: links are
Open's own, and the sentinel and generic-walk fallback handle multi-cycle and malformed L.
