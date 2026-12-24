# Check: R2 streaming-induction (adversarial, R2)

**Verdict: the STOP is sound as a route verdict (0.12 of the 10 GB/s need at best). One charge is overcharged and one
floor is CONDITIONAL, so "every member nets negative" is too strong for the offline-fused member.**

## What holds
- Decisive count: the arena stage is 755,021 strips x 11.69 ns = 8.82 ms (prices.md s3 elim_construct). Pass1 + arena - bar
  = 33.41 + 8.82 - 8.05 = 34.18, matching holes-output Runs->ThinQ+Arena. The replaced sum of 81.26 is right.
- D1 (Open's right end is never executable online) follows directly from the arrival law: the last D-item holds row n-1.
  Measured 0.0000 on 8/8. Rigorous within its scope.
- Exactness evidence is internally consistent. fronts8-agg shows exact 8/8 for every schedule, final == bands. synth.txt shows
  bad = 0 on 3,600 cases. Per-block step ratios are 1.040-1.171. I did not rerun the scripts; the outputs agree with the
  file's tables.
- Fusion cannot remove elimination or seal work, only the separate arena pass. The step count rises; it does not fall.
  Seal's I-starts need the final kept order.

## Errors found (none flip the verdict)
1. **Wake checks are overcharged for online_closed.** price.py charges 2 checks per thin run: 14.39M x 2 cyc = 5.90 ms.
   But online_closed has decided-on-growing = 0, so a thin run can never fire a step. Widths can be kept as lazy position
   differences, and checks are needed only at closures (about 2 per strip): 1.51M cyc = 0.31 ms. Corrected online_closed
   net saving = 8.299 - 1.749 - 0.31 - 2.477 = **+3.76 ms** at the step floor (the file says -1.82). Dropping the fired
   triggers too, at the hard floor: 8.299 - 0.903 - 0.31 = 7.09 ms. That is still < 8.05. The online members stay STOP.
2. **The ceiling's store floor (7.48 stores/strip) is CONDITIONAL and not minimal.** It prices linked-list patches for
   both lists. By the arrival law, both initial orders are arrival orders: rows in sequence, and F within a byte through a
   per-byte cursor. Initial links can therefore be implicit (array order). That leaves about one packed record store per
   node (2.39 nodes per strip) plus a cursor store, about 3.4 stores = 1.7 cyc = 0.26 ms. The offline-fused member's ceiling
   is then about 8.88 - 0.26 = **8.6 ms**, which is 1.07x the bar and not arithmetically excluded. Reaching it needs fused
   node creation <= ~5.3 cyc/strip. Against that sits the CONDITIONAL plausible 33 cyc (saving 3.77). The candidate's own
   proposed native measurement is the right test for this one residual.
- Minor: the strips_raw write is priced with a *read* row (seq_read_l1l2_byte). It is immaterial (0.05 ms).

## Escaping premises considered
- Hiding elimination in Pass-1 latency slack: the pricing model sums CPU ms per stage. No price row credits co-issue, so
  this cannot be credited without a measured fused row. The file's "stage headroom" allowance (hard floors: 9.64) is stage
  optimisation to floor, not fusion.
- Reverse feeding: the forward-only Huffman/MTF state forces storage. This is correctly charged as a second pass.

## Bottom line
Best member <= ~8.6 ms x1 (CONDITIONAL floor), vs the 69.74 ms needed. STOP as a 10 GB/s family is sound. As a
bar-level production tweak (offline fusion of the arena into Pass 1), it is open only at about 1.07x bar, pending the
single native per-strip measurement.
