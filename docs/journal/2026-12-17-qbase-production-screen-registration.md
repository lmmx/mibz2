# 0.5.33 Qbase production screen: frozen registration

Status: **draft, not yet frozen.** It freezes when a reviewer other than its author accepts it
and the candidate pin below is filled with the exact reviewed head of #3612. Nothing is
measured before then. Claim: `release-0-5-33` (#3613). Policy: PERFORMANCE-POLICY §2c (a
default-path change to output assembly needs a bounded physical transfer screen before
production merge) and RELEASING §3.4.

## Question

Does the Qbase deferred interval tour, ported to the 0.5.32 direct contiguous route (#3612),
keep a wall-time gain on the complete public `decode_parallel` call against released v0.5.32,
without a Wikidata loss or a `text` loss outside the delegated envelope?

What is and is not known. Staged on the i9 (#3481, readback #3604), ten unrestricted threads,
Wikidata ×4: qbase 146.76 ms (5.715 GB/s) against the matched fused arm 160.49 ms (5.227 GB/s),
paired API ratio 0.9179 [0.9117, 0.9241], CPU 0.9278, process wall 0.9572, peak RSS 0.9962. The
fused comparator was staged on the 0.5.31 tree. Released 0.5.32 measured 160.6 ms (5.222 GB/s)
in the integrated build (#3586, #3608). The transfer to the integrated 0.5.32 tree is
**unproven**; `text` ×8 qbase/fused was 1.0277 [0.9969, 1.0595] and is the watched guard.

## Inputs (exact)

| role | pin |
|---|---|
| candidate | `CANDIDATE_PIN` (reviewed head of #3612; the squash is not measured) |
| baseline | v0.5.32 = `5d90372e61ac18445aeae3bed08ead16aebf898e` |
| recipe | `bench-release-decode-parallel-guards` (#3614), queue row `args=CANDIDATE_PIN,v0.5.32`, `refs=` pinning both |
| harness | each side's own `ab` (`mibz2-whole`), built by the recipe from its exact commit |

Untimed correctness precedes timing: the 932-program diagnostic (`wikidata_x4_programs_accepted`,
932 accepted, 838,800,784 B, bytes equal the forced bypass) is recorded in the #3612 handoff and
repeated on the review head; the count is a test input, never production policy.

## Design

Complete public `decode_parallel`, one newly allocated contiguous `Vec<u8>` returned and hashed
by the harness, unrestricted (`--unpinned`, every online CPU, nothing held), 12 paired rounds,
threads 10 and 20. Corpora: Wikidata ×4 (838,800,784 B, the primary cell), Wikidata ×1, `text-x8`,
`text`, `random` (all checked in or built from `bench-data`; their SHA-256 are the recipe's).
Charged to both sides: construction, validation, allocation, recovery, copying, final hash.
Expected duration 60–90 min; budget cap 90 min.

## Validity (all required, else the run is invalid, not a pass or a fail)

1. exit 0, every sample succeeded; bundle SHA-256 equals its sidecar and receipt.
2. every corpus's output hash is identical in both arms in every round.
3. `dispatch.txt` shows the direct contiguous route in every Wikidata cell on both sides. (The
   route for the guard corpora is recorded, not required.)
4. the console names the candidate and v0.5.32 by the exact commits above.
5. machine regime (governor, EPP, turbo, cpus allowed) equal between arms, as the recipe records.

## Decision (frozen)

Judged by `bench/primary_tradeoff.py` on the paired geometric API ratio candidate/base with its
95% interval, and reported for wall, CPU and peak RSS separately, with median ms and decimal GB/s.

- **Transfer PASS:** Wikidata ×4 at 10 threads has an API interval wholly below 1, there is no
  Wikidata cell (×4 or ×1, 10 or 20 threads) with an API interval wholly above 1, and the `text`
  guards (`text-x8`, `text`) are inside PERFORMANCE-POLICY §2 rule 2: no loss beyond noise, or a
  loss inside the delegated envelope (every text cell at most 5% slower by point estimate, a
  Wikidata cell at least 5% faster beyond noise, its conservative gain at least three times the
  largest text loss). `random` and peak RSS are secondary: a loss beyond noise or RSS above 1.02
  is reported and weighed, not an automatic veto.
- **Transfer FAIL:** any Wikidata cell wholly above 1, or a text loss outside the envelope. It
  blocks merge. A concrete transfer defect may then be isolated and repaired under a fresh
  qualified pin; no repeat of this run to chase a pass.
- **INCONCLUSIVE:** the ×4 10-thread interval includes 1, or the run is invalid. It is not a
  pass; the only follow-up is the smallest justified one under the existing frozen rules.
- Release rule (owner, 16 December 2026): no 0.5.33 without a measured Wikidata ×4 speedup, so
  only a Transfer PASS proceeds to merge, §5c and §3.5.

Reported alongside: the fraction of the staged gain transferred, `ln(candidate/base)` against
`ln(0.9179)`; the staged figure is a different baseline, so this is context, not a criterion.

## What this does not decide

§5c recalibration (the worker cost model has changed) and the §3.5 preflight follow on the merged
candidate and are separate frozen steps; a screen pass is not a release pass.
