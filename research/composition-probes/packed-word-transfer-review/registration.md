# Packed-word physical-transfer readiness review

Claim: `decoder-composition--packed-word-transfer-review`.

Question: does the #2396 composition retain its capacity precondition after #2404, and what
exact candidate/control can join the held physical composition screen without duplicate runs?
This review owns only this directory. It changes no decoder, queue, recipe, acceptance rule,
or prior frozen verdict. Budget: at most two hours; existing suite once, one bounded additional
untimed concurrency/mixed-level parity sweep, static dependency review, one handoff. No VM
performance comparisons, physical runs, or new generic measurement infrastructure.

Code pin: `f6922c9379fd072654de87416ab2e99fdfb79f4a`, including #2404. The #2396 subtree is
unchanged from its merged head `1029ac26079198a3c43dce31d9957bbddeb0430e`. Its historical
standalone binary must not substitute for a rebuild with the repaired path dependency.

Validation: run #2396's complete release suite; run the safe review executable with two fixed
arms (`C2_co12_s16_s8`, `P1_full_k8_s32_w8`) at 1/4/8/12 threads on concatenated mixed block
levels, Open-to-text chimeras, and RLE-dense Open. Require byte equality with known original
bytes and shipped decode; preserve the full output. This is safety/correctness evidence only.
Any failure stops this candidate's screen preparation and is retained with an exact witness.

## Prospective physical comparison to carry into the existing registration

This is a concrete handoff contract, not a ready tag, queue authorisation, or assertion that
the held screen already covers #2396. The queue/recipe holder must inspect and freeze the final
combined input pin and budget before data. An adoption registration retains C6 independent review.

- Machine: physical i9-10900K. Toolchain: root `rust-toolchain.toml` (1.99.1); use the existing
  screen's identical release flags and placement for both arms and record them. Do not mix
  default and JCC-aligned binaries within a comparison.
- Candidate: #2396 `P1_full_k8_s32_w8`; matched baseline: its own `C2_co12_s16_s8`, both built
  at `f6922c9379fd072654de87416ab2e99fdfb79f4a`. Choose P1 before physical data because it won
  the paid 1T CPU comparison consistently in both builds; do not select P3 for its peak rate.
  Shipped `BzReader` is contextual only; a different probe's C2 is not this matched control.
- Primaries: exact existing screen Wikidata x4 (source `bench/wikidata.json`, compressed SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and its pinned text input.
  Record the final x4/text compressed and decoded SHA-256 values in the executable registration.
  Guards: existing pinned records/random/runs inputs plus the RLE-dense Open guard in #2396.
- Counts: 1/4/8/12 on primaries, guards at 1 and 8. Sequential `decode_seq_sink` at 1T;
  `decode_parallel_vec(..., MagicFinder::SafeF4)` at higher counts, matching the existing
  barrier-pool output materialisation contract. Compare the same output semantics within each
  count, charge scanner, allocation, fallback, output delivery and destruction. No prebuilt
  objects, excluded scanner, or isolated Track A evidence may substitute.
- Metric: elapsed wall measured with `Instant` enclosing the entire decode and output
  consumption/destruction; CPU and RSS are diagnostics. Verify decoded SHA-256 before timing.
  Rotate/interleave matched arms; reuse the existing screen's paired protocol, confidence and
  validity calculations, A/A control, placement and thermal checks. Do not merge CPU-time
  samples into a wall-time series. Freeze final rounds and duration with the held recipe before
  data; target 10–15 minutes for the complete screen, not an additional unbounded arm matrix.
- Decision: a credible primary wall regression at any included count means REGRESSES and
  blocks adoption. A valid primary improvement with no credible primary loss is TRANSFERS
  only within screened coverage; secondary/RSS limits stay PERFORMANCE-POLICY §2. Valid
  neutral/uncertain evidence is NO-TRANSFER or INCONCLUSIVE as appropriate, never a pass.
  Invalid parity, pins, placement or protocol means VOID. No automatic repeats to chase a pass.
- If the held #2391/#2392 run has already frozen or would exceed its budget, do not mutate its
  contract or duplicate covered cells: preserve this comparison as a separately registered
  small follow-up through the same machinery after legitimate acquisition. Pending #2398 is
  excluded until its own B5/B6 hold is resolved at an exact repaired head.
