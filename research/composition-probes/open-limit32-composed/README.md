# open-limit32-composed: Open's thin-strip LIMIT 16 -> 32 in the whole decoder

Investigation `decoder-composition--open-limit32-composed` (hold of the same name), drawing on
[explore-open-limit-landscape](../../../docs/notebook/2026-12-02-explore-open-limit-landscape/README.md)
@f9113c95. That probe measured only the Open kernel (Callgrind Ir and 1T paired wall on its
233 Open Wikidata blocks): `LIMIT = 32` with a `w > 16` OutQ16 fast path and a recalibrated
`Cap::dense` cut Open Ir by 3.34% and Open wall by ~2.5% (VM). The question here is whether that
survives in the **whole decoder** (headers, scan, MTF, routes, walk, RLE1, CRC, the parallel
reader) on real `wikidata.bz2`, and what it costs elsewhere.

Branch-only research: the candidate is `limit32.patch` applied to master `f9113c95`. Nothing
here changes `src/` on master (`src/open.rs`/`src/open/outq.rs` are owned by
`default-a5a6a-fast-build` while it is held); an adoption would go through that surface's owner
and the ordinary C6 gates.

## The patch (`limit32.patch`)

1. `open::LIMIT` 16 -> 32.
2. `OutQ16::push` (shipped unguarded path): a second fast branch for `17 <= w <= 32` writing one
   fixed 32-rank iota block when `f + 32 <= C`, so 17..32-row thin runs avoid `push_slow`
   (the probe's "coupled invariant #1": without it they all go cold, +15.7% Pass1 Ir).
3. `Cap::dense`: `DENSE_M` 256,000 -> 288,000 and the ratio 0.27 -> 0.30, so the dense
   Wikidata blocks whose retained rows grow at LIMIT 32 (probe max m 258,542) stay in
   OpenCells (the probe's "coupled invariant #2"); high-m/n text blocks (m/n ~0.42) still
   route to Segmented.
4. `mtf-fold`'s guarded `push_thin_fast` defers `w > 16` to `push` (research feature only;
   keeps that build correct).

## Frozen before data (2 December 2026; committed 17:04:56Z, before any timing)

- **Exactness:** candidate `cargo test --release --lib` passes; every `ab` run's output hash is
  identical across arms on every file (ab checks it).
- **Measurement:** `examples/ab` built once per arm (base = master f9113c95, cand = patch),
  `ab run --arms mibz2,cand@CAND_AB --threads 1,4 --rounds 12` on `wikidata.bz2`
  (bench/wikidata.json, SHA-256 checked, 431 blocks, 209.7 MB decoded) and on the `ab gen`
  corpora at default scale; this 4-vCPU cloud VM, default codegen, idle-gated by ab's
  `--max-busy` default.
- **Decision:** PROMISING (worth an i9 confirmation through the surface's owner) only if all hold:
  (a) wikidata 1T paired wall ratio cand/base geometric-mean 95% CI upper bound < 1.000;
  (b) wikidata 4T CI upper bound <= 1.005;
  (c) wikidata 4T peak-RSS median ratio <= 1.01;
  (d) every other corpus at 1T and 4T has point ratio <= 1.02.
  Otherwise NO WHOLE-DECODER GAIN for this patch on this VM, recorded as a scoped finding.
- **Budget:** about 2 hours wall; at most two distinct rescue variants (e.g. LIMIT 24) if (a)
  fails narrowly with an identified cost; no unchanged rerun to pass.

## Log

### 1. Candidate tests (committed 17:10Z)

`cargo test --release --lib` on the candidate: 219 passed, 4 failed, 2 ignored. Every failing
test's exactness assertion (`out == plain(...)`) passes before it fails; the failures are
fixture calibrations to LIMIT 16, not wrong output:
- `open::dense::dense_band_gate_edges`: pins `Cap::dense` (expects m 243,000 at the test's n;
  the patch gives 270,000), the intended change.
- `open::b5::wide_links_on_full_blocks`: "0 thick strips": its mean-40 synthetic column has
  no strip wider than 32, so the wide-link path it exists to cover is not reached.
- `open::mux::regions_live_before_their_last_read`: poisoning `OrderBeforeNodes` goes
  undetected on the n = 900,000 column for the same reason (no thick strips use the order).
- `open::b5::queues_fit_in_out_on_full_blocks`: 888 overflow chunks (expects 0) on a
  synthetic mean-60, 12-byte-alphabet full block: at LIMIT 32 most of its rows are retained,
  so the thin queues outgrow `out` and spill to `Spill::ovf` (extra heap on such blocks). Real
  Wikidata's max m (probe: 258,542 of ~900k) fits; a production version must re-fixture these
  four tests and price the spill on run-heavy inputs.

### 2. Comparison 1 (frozen above): NO WHOLE-DECODER GAIN, with zero exposure (committed 17:33Z)

A first launch named the candidate arm `cand@EXE`; ab ran no decode for it ("unknown arm
cand"), so that file is void and not kept. The corrected run (`results/run2-default-arm*`,
arms `mibz2` and `mibz2@ab-cand`, 12 rounds, all 7 files) has identical output bytes on every
file and thread count. Wikidata 1T wall 1.030 [0.955, 1.111], 4T 0.997 [0.924, 1.076]; RSS
27/27 MB and 83/84 MB; other corpora 0.917..1.073 point, every CI spanning 1. Clause (a)
fails: **NO WHOLE-DECODER GAIN** by the frozen rule.

**But the comparison never exercised the patch.** `Plan::lazy` puts the open kernel only on
plans of `LAZY_FROM_THREADS = 8` workers or more (`src/parallel.rs:3001`, plus the i9's
trimmed plans), so the `mibz2` arm at 1 and 4 threads inverts with `Cells`. Callgrind of
`examples/bzcat 1` on wikidata confirms it: total Ir 4,203,510,645 base vs 4,206,239,296
cand (+0.065%), with every hot function (`cells::Kernel::induce_cells` 683.6M, `slots`
621.4M, `write_owned` 232.7M, `runs::front_avx2`, `decode_runs_bmi2`) byte-for-byte equal in
cost, and no `open::` symbol in the top 30 (`results/cg-bzcat1-*`). The verdict stands as
recorded, and it answers nothing about LIMIT 32: it is a measurement of an untouched path.

## Comparison 2, frozen before data (committed 17:33:10Z, before its runs): the forced lazy route

- **Arm:** `mibz2-workers-lazy` (`StreamDecoder::workers(t, .., lazy = true)`: OpenCells at
  any thread count) in both builds: `--arms mibz2-workers-lazy,mibz2-workers-lazy@ab-cand
  --threads 1,4 --rounds 12`, same files, same VM, same builds as comparison 1.
- **Diagnostic (deterministic, recorded, not judged):** Callgrind total and per-function Ir of
  `ab child mibz2-workers-lazy 1 wikidata.bz2` in both builds.
- **Decision:** clauses (a)-(d) of comparison 1, read on this arm. PROMISING only if all hold;
  else NO GAIN on the lazy route on this VM.
- **Budget:** inside the original 2 hours; this is the last wall comparison before writing up,
  unless (a) fails narrowly with an identified cost from the Ir diagnostic.

### 3. Comparison 2 (frozen above): NO GAIN by the rule; wikidata 4T disjoint faster (committed 17:47Z)

**Diagnostic, deterministic** (`results/cg-lazy1-*`, Callgrind of `ab child
mibz2-workers-lazy 1 wikidata.bz2`, one worker, identical output hash `a8830caee5c511a6`,
209,700,196 bytes): total Ir **4,215,143,186 -> 4,169,754,941, -45.4M (-1.08%)** of the whole
decoder (Huffman, MTF/runs front, routes, walk, RLE1, CRC, ab's hash). That reproduces the
probe's matched-codegen Open-kernel saving (-48.5M Ir, `u16_wide` vs `u32`) almost exactly in
the composed decoder: nothing outside the open kernel gave it back. The line-level split
(`results/cg-lazy1-diff.txt`) has the probe's shape, `induced_with::<Narrow>` down and
`Walk::run::<4>` up; callgrind_annotate's per-line attribution moves with inlining, so only
the total is a claim.

**Wall, 12 paired rounds** (`results/run3-lazy-arm*`; identical bytes on every file and
thread count):

| file | 1T wall ratio [95% CI] | 4T wall ratio [95% CI] | 4T CPU ratio | 4T peak RSS |
|---|---|---|---|---|
| wikidata | 0.958 [0.874, 1.050] | **0.900 [0.834, 0.970]** | 0.954 [0.882, 1.033] | 39 / 39 MB |
| text | 1.029 [0.923, 1.147] | 0.919 [0.789, 1.070] | 1.002 | 70 / 70 MB |
| records | 0.998 [0.907, 1.098] | 1.094 [0.998, 1.198] | 1.053 | 65 / 64 MB |
| random | 1.034 [0.971, 1.101] | 1.051 [0.962, 1.150] | 1.029 | 63 / 62 MB |
| runs | 0.914 [0.807, 1.036] | 0.934 [0.850, 1.027] | 0.958 | 32 / 30 MB |
| pattern | 1.006 [0.899, 1.125] | 1.050 [0.922, 1.195] | 1.076 | 42 / 41 MB |
| onebyte | 0.982 [0.890, 1.083] | 1.024 [0.903, 1.161] | 0.999 | 52 / 52 MB |

Clauses: (a) wikidata 1T upper bound 1.050, not < 1.000: **fails**. (b) 4T upper 0.970 <=
1.005: passes. (c) RSS 39/39 MB: passes. (d) point ratios above 1.02 on records 4T, random
1T/4T, pattern 4T, text 1T and onebyte 4T: **fails**. **Verdict: NO GAIN on the lazy route
on this VM** by the frozen rule. Kept as recorded.

What the numbers can and cannot say. The paired wall CIs here are 8-20% wide on a shared
4-vCPU cloud VM (ab's `others busy` 0.04-0.30), several times the effect the deterministic
count predicts (~1% of the 1-worker decode). The (d) "regressions" sit on corpora that
mostly never reach the open kernel (random and records are not run-route Open blocks; their
CPU CIs span 1), and the one disjoint result is a wikidata 4T *gain* (0.900) larger than the
Ir saving can explain at 1 worker. Neither direction should be read as the effect's size.
This VM cannot resolve a 1% lever by wall; the deterministic Ir count can, and it agrees with
the probe.

## Findings and what follows

1. **Measurement trap (reusable):** `ab`'s `mibz2` arm (and `BzReader::parallel`, `bzcat`) runs
   the open kernel only from `LAZY_FROM_THREADS = 8` workers (or the i9's trimmed plans). On a
   machine with fewer than 8 CPUs, an Open-kernel change measured on the default arm has zero
   exposure. Use `mibz2-workers-lazy` (or an i9 recipe at the shipped 8/10-thread plans).
   DECODER.md's twenty-seventh-pass note ("ab's 1T arm never runs OpenCells") is the 1T case of
   this. It applies to 2-7 workers too.
2. **The LIMIT 32 Ir saving composes:** -1.08% whole-decoder Ir (-45.4M of 4,215M) at one
   lazy worker on all 431 real Wikidata blocks, exact, the same size as the kernel-local
   saving. No other station pays for it.
3. **Wall on this VM: unresolved.** Two frozen comparisons say NO GAIN, one with no exposure.
   The exposed one has a disjoint 4T wikidata gain and noisy point losses on corpora that do
   not run the kernel.
4. **Production cost not yet priced:** four kernel tests are fixtured to LIMIT 16 (section 1).
   One of them shows a real cost class: run-heavy synthetic full blocks spill 888 queue
   chunks to `Spill::ovf` at LIMIT 32 (none at 16). A production version needs those fixtures
   rewritten and the spill priced on run-heavy inputs, plus `Cap::dense`'s 0.30 checked against
   text's dense blocks (m/n ~0.42, still refused).

**Next eligible step (not taken here):** the open kernel's surface (`src/open.rs`,
`src/open/outq.rs`) is held by `default-a5a6a-fast-build`, whose own `stop_test` concerns the
same OutQ16 push. Whoever next owns that surface can carry `limit32.patch` as one more arm:
re-fixture the four tests, price the overflow spill, and judge wall on the i9 at the shipped
8T/10T plans, where the open kernel actually runs and the VM's noise is absent. Under the
VM-to-i9 transfer prior for compute levers (about 0.2-0.5x), expect about -0.2..-0.5% of
i9 worker time from this lever alone: small, and composable with the Pass1 work that the
probe found to be 37.5% of Open Ir.

### Side measurement: in-place RLE1's data movement (rle1_profile.py)

Before choosing this question I sized the parallel `rle::unrle_in_place` opportunity the
open-work-anatomy notebook pointed to, using a Python re-encoding of the real Wikidata output
into approximate 899,981-byte blocks (`rle1_profile.py`; the block cuts are approximate, the
run statistics are not): 12,029 RLE1 runs in 209.7 MB (about 28 per real block), 59 of 234
approximate blocks with shift > 0, and the in-place algorithm moving ~239 MB of bytes for
209.7 MB of output (a minimal sign-scheduled order would move ~189 MB; out-of-place 210 MB).
That ~50 MB difference is ~1.5% of worker time at best, the same envelope that
`lanes-zero-stitch-l6a-build`'s post-walk fusion dissection (#1396, 1.0-1.2% E2E headroom)
already closed, so I did not pursue it.

*Timestamps:* section headings give the author times of the commits that recorded them. Rebasing
onto master rewrote the committer dates, so the author times are the record. The comparison-2 rule
(17:33:10Z) predates the lazy-arm Callgrind and ab runs, which started after that commit was pushed.
