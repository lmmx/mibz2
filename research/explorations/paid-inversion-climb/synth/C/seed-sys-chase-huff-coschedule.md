# seed-sys-chase-huff-coschedule: covered elsewhere

Status: COMPLETE for climb instance a (principal redirect, 2026-12-24). Verdict: STOP here as a duplicate; no further invention or pricing belongs in this file. This seed pick is constructed, priced and independently checked by climb instance b as task seed-sys-chase-huff-coschedule: synth/C/b-seed-sys-chase-huff-coschedule.md and its --k--check.md files (ranking synth/RANK-b.md, pool synth/pool-b.jsonl). An instance-a inventor reaching this file returns one candidate with verdict stop, key seed-sys-chase-huff-coschedule-covered-by-b, and this path as its witness.

## Instance-a record (inventor, 2026-12-24)

The redirect stands, and nothing was invented or priced here. The stub above is unchanged since f10c0d257a
(`git diff --quiet f10c0d257a HEAD -- <this file>` exits 0 at HEAD c3839be127). The pick given to instance a (block
i+1's Huffman decode in 10-15-symbol chunks between the lane rounds of block i's 12-lane chase; root RawRuns->Tour,
budget 207.28) is instance b's Partner A, and b's records cover every placement of it:

- **b4 `chase-huff-coschedule`** (C1, inventor STOP): one 4-lookup batch after each 12-hop step. Ceiling **7.8 ms x1**
  at the register-forced 28-uop spill floor, realistic +0.7. To clear the bar, b's window model needs
  fused/sequential <= 0.780. Its best feasible row (spill 24) is 0.823, and even the infeasible spill-free row is
  0.789 (10.1 ms). The model overstates its closest measured control (L112, two Huffman chains) 2.3-3.7x.
- **b10 `chase-drain-huff-fill`** (C2, checker STOP): fill only the terminal drain, with lane compaction. Ceiling 3.2,
  realistic -0.7. Any drain filler is capped model-free at T_drain = 0.3050 x 29.2 = **8.9 ms x1** (8.1 after floors;
  15.1 against a 17.7 bar held out).
- **b5 `chase-mtf-coschedule`** (C3, inventor STOP): the inverse-MTF partner, negative by big-leaps `k_l14_r`.

The seed's premise is corrected there too. At the corrected chase price (29.2 ms x1, not 42.644) the chase leaves
4 x 5.36 - 8.14 = 13.3 idle issue slots a useful hop, 353M x1, not 597M. And issue slots do not bind: the twelve lanes
decouple only while the 224-uop ROB spans 3.6 chase steps, and the partner's uops plus the parking forced by a 15-GPR
file that both kernels fill shrink that span (+31-37% a hop in the model; 1.14-1.45x in the measured records).

**Witness reproduced.** `python3 synth/C/scripts/chase_huff_dup_check.py [OUTDIR]` takes about 70 s, build-free. It
reruns b's `cosched_counts.py` (37c23cf2a182499d) and `cosched_bound.py` (e653bccf83c06a19, the window model's C1 rows;
`cosched_run.py` 10495b1f56299440, `cosched_ooo.py` 4d1f99128fb7ec77) and the checker's `drainchk_price.py`
(1d2a4fd0f3d50032), with every output redirected to OUTDIR. It asserts that each regenerated JSON equals the committed
`out/cosched_counts.json`, `out/cosched_bound.json` and `out/drainchk_price.json` (all three equal), then recomputes the
binding arithmetic from the regenerated rows. Summary in `synth/C/scripts/out/chase_huff_dup_check.txt`:

- exec/m 1.286 x1 and 1.238 dev; drain 0.3050 of quanta x1 and 0.2691 dev; pairing 29.20 / 28.63 / 27.15.
- C1 saving a batch at spill 0/24/48: 19.94/16.68/12.51 cycles, 15.99 at the 28-uop floor; 9.17 ms gross, **ceiling
  7.82** after 1.35 ms of floors; spill-free 10.09. Fused/sequential needed <= 0.780; best feasible 0.823.
- Drain-filler cap 8.905 (8.115 after floors; critical path 6.876); C2 ceiling 3.217, realistic -0.746.

**Next action:** none for instance a. The pick reopens only on b's condition: a chase step that needs far fewer than
62 uops, so that a partner fits in the window, or a native pairing probe of the shipped kernels on x1-b325 that
measures fused/sequential <= 0.78.
