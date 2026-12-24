# Check: R7 segment-stitch-delivery (adversarial, independent)

State: SKELETON (2026-12-24), round R7 check, build-free.

## Question
Is the inventor's CONDITIONAL (D0 1.90-5.86 ms; D-stitch 7.33-32.06 ms; relief 16.0-26.5 ms vs radix; scoped
IMPOSSIBILITY "successor = rank"; STOP segment-independent parsing; S_B window shrinks) exact, fully charged and
correctly budgeted against A_10 = 72.0 ms (4.76 ns/run)?

## Plan
1. Exactness attack: primary row, periodic blocks, multi-cycle crafted L, RLE1 seam, bucket boundary, acceptance test.
2. Uncharged operations / free oracles: record table fill, anchor choice (r0 = record at row p), visited field, re-basing,
   K consumer gathers, emission.
3. Independent recount on >= 3 fresh blocks (include held-out ids) not in {20,56,91,178,229,278,297,361}.
4. Recompute costs with P9/P10 realisation; compare to A_10 and to the S_B window.

## Progress
- 2026-12-24: read candidate, scripts, Lean; independent counts on fresh blocks 130, 165 (fit), 244, 270, 350 (held-out)
  (`chk_counts.py` -> `chk_counts.jsonl`): z equals census-text on all 5; Lemma S true on all records; END-TO-END
  functional D-stitch simulation (8/12 interleaved lanes, K = 96/256 index anchors, acceptance test, prefix-sum stitch,
  sequential consumer from (record, offset) sources) rebuilds T byte-exact on all 5 x 4 configurations.
- z_seg(K=96) recounted by a fully independent bytes.find greedy (`chk_zseg_naive.py`) on 130 and 270: equal to the
  sub-SA count exactly (73,416; 117,034). Pooled z_seg96/z = 2.86 on my 5 (inventor 3.52 on its 8): STOP stands.
- Copies whose FULL length has a source inside the own segment (any source, not ct's one SRC): 0.19-0.34 (K=96),
  about 2x the candidate's 0.158 (which used one nearest-in-rank source). Conclusion unchanged (minority).
- Next: crafted multi-cycle / periodic exactness test; repricing with realisation; S_B window audit.
