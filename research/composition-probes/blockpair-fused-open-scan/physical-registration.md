# ColumnDirect: frozen physical i9 wall transfer screen

C1a diagnostic under PERFORMANCE-POLICY §2c/#2397; **no production acceptance**.
Freeze this registration and executable runner before the first physical data. One
attempt, expected 10–15 minutes including normal preparation; 900-second hard cap
plus at most 15 seconds termination grace. Build, data-fetch or activity overrun is
INCOMPLETE/VOID, never a reason to weaken a rule or rerun unchanged to obtain a pass.

## Inputs, question and implementation

Source `01291e078c870f5da068b70cf70aaf7d4fe05939`, descended from #2384's
archive integration `e3e80e46` and #2404's absolute-capacity repair. Both research arms
use the repaired `fused-scan-mtf`; no old unsafe dependency snapshot is fetched.
Physical binary uses Rust 1.99.1, checked-in release profile and baseline x86-64
codegen; no RUSTFLAGS, encoded flags or release-profile environment overrides.
Runner checks all decoder, adapter, build/configuration and corpus-generator paths
against that pin and records exact ready commit, binary SHA-256 and environment.
The candidate is safe A1_stream_fix with l1_gate=8 and SafeF4; baseline is matched
V2b_L16_S8_E2a_W4. The failed A2/A3/A4 paired-Huffman arms are excluded because
this distinct question is the paid direct-column bailout, not their unchanged retry.
Shipped `mibz2::decode_parallel` is contextual at every count, not a replacement for
the matched baseline or a production equivalence assertion.

The same paid wrapper discovers byte-aligned candidate stream heads, runs sequential
piece decoders on at most T workers, and stitches complete output in order for both
research arms. A false split retries the unchanged whole-input decoder. Every phase,
including discovery, allocation, decoder/CRC, scheduling, fallback and full output
assembly, is inside `Instant`; file I/O and SHA-256 validation are outside. Single
streams use each arm's native block parallel path; one thread uses the original
sequential decoder in both arms. This is a material, explicitly scoped composition
with the existing stream-split oracle, not a claim that the original multistream
parallel function scaled. `workers` reports usable spawned worker slots bounded by
stream/block task count; it is not sampled CPU utilisation. Primary cells require
all requested slots; tiny guards may legitimately use fewer and must report them.

## Workloads and pairing

- Primary: pinned Wikidata x4, compressed SHA-256
  `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`,
  and standard `ab gen SCALE=8` text from pinned v0.5.22
  `88178376434fea67bcdb08db1eecc4f73f2ed1f6`; each at 1/4/8/12 threads.
- All five standard `ab gen SCALE=8` secondary guards: records, random, pattern,
  onebyte, runs, at 1/8 threads. No guard is hidden by an aggregate score.
- Original probe's deterministic 8 MiB generated text at 1/8 threads is supplemental;
  it cannot supply the primary win or waive a standard-primary regression.
- Nine fresh-process rounds per cell, three arms in lexicographic permutation order
  cycling by round (the six permutations then first three). Every arm/cell is paired
  by round; no sample filtering, replacement or retiming. 540 measured samples.
- Independent five-pair base/base A/A controls on Wikidata/8 and text/8 precede the
  comparison; alternate aa0/aa1 order. 20 control samples. Geometric-mean ratios must
  each lie within [0.97,1.03], or the whole screen is VOID.

Before timing, independently decode each compressed input using Python libbzip2 and
record compressed and decoded SHA-256 and byte count. Every sample must match its
reference. Physical machine must be i9-10900K, ten cores/twenty available hardware
threads, unlimited CPU quota. Before each sample, wait for observed background
activity <= two logical CPUs over 0.2 seconds (maximum 15 seconds per sample, within
outer hard cap). More than 0.5% aggregate CPU steal invalidates the sample and run.
All sample wall/RSS/steal values must be finite; wall/RSS positive. Any nonzero child,
timeout, fallback, missing/duplicate/unexpected cell or primary worker-slot shortfall
is VOID. Preserve all raw rows and the precise cause. Peak RSS is captured before
post-clock SHA-256; it includes compressed input and complete delivered output.

## Frozen readback decision

Use repository `mtf_fold.paired_ratio_ci`: geometric mean of paired wall ratios and
two-sided 95% Student-t interval on their logs; elapsed wall time leads every report.
Compute candidate/base and candidate/shipped intervals, absolute median milliseconds,
and paired peak-RSS ratios for every cell. No CPU proxy substitutes for elapsed time.

1. **REGRESSES:** any standard primary candidate/base wall interval lower bound >1.
   Do not port this composition, regardless of CPU or RSS; record affected cells and
   retain any other useful component result only for a distinct bounded repair.
2. **TRANSFERS:** no primary regression, and at least one standard primary wall
   interval upper bound <1. This earns ordinary scoped production assessment only;
   inspect every secondary and memory trade-off under §1–2 before proposing a port.
3. **INCONCLUSIVE:** valid evidence establishes neither result. Record uncertainty;
   do not treat it as a pass or retry the unchanged registration.
4. **VOID/INCOMPLETE:** failed validity or budget, with exact cause and retained rows.

List every secondary >5% point loss and every RSS >10% growth, plus all other cell
values; TRANSFERS never overrides those standing production rules. Known historical
paired-Huffman obstruction remains frozen. No new owner sign-off is needed for this
diagnostic; ordinary production gates remain for later adoption.

## Publication and readback

`transfer.sh` creates a new timestamped target directory, captures its console, and
bundles on success or failure using existing `bench/bundle.sh`. Publish through a
reviewed/green `bench-column-direct-transfer` recipe and exact ready tag with separate
ordinary queue ownership. No run under this investigation's hold alone. Verify no
returned exact-pin evidence before publishing. Read returned archive from the evidence
branch, verify #145's SHA-256, then run `python3 .../transfer.py DIR --readback` from
the exact ready tree; record verdict and port/repair/defer action in a durable delta.

## Pre-data implementation repairs (3 December, no physical attempt yet)

Active source pin is now `287341f5843dbe03fb229935a3cd1f5c7bf26655`, superseding
`01291e07` solely for post-clock verification implementation. Timed decoder code and
all rules above are unchanged. The pure-std research SHA helper copies its entire
input and uses scalar SHA; applying it to all 839 MB Wikidata x4 outputs risks using
the finite screen budget mostly on verification. The adapter now streams output to
system `sha256sum` **after** wall/RSS capture, with no extra Rust output copy. Exact
SHA parity remains mandatory per sample; an empty/abc/1 MB hash-equivalence test
passes. No physical data prompted this repair or source-pin update.

Root examples and the standalone probe now build in separate target directories
`target/column-direct-transfer-build/{root,probe}`. A local repeated build exposed
Cargo reuse of incompatible LTO objects between the two release profiles; isolation
repairs that preparation failure without changing either registered profile.

## Current receipt routing and exact compiler verification

Master #2401 (`f5327e29`) retired issue notices while this preparation was in flight.
The publication/readback paragraph's #145 reference is superseded: use immutable
`receipts/bench-column-direct-transfer/.../evidence.json` on the evidence branch for
the bundle path, evidence commit and SHA-256. Queue entry must declare `expect=15m`.
No issue message or manual workstation-owner action is part of this experiment.

The source guard pins `tests/common` (the actual `ab gen` input), not unrelated
frontier tests; it also pins imported mtf_fold/text_knee/wikidata helper files. Their
diff, all decoder and adapter source, corpus generators and build settings remain
empty against active source287341f5 after merging current master. This avoids a
false preparation failure from #2401's unrelated receipt tests without admitting any
changed benchmark input. No data or frozen decision changes.

Author verification now also ran **Rust1.99.1**: all eight source-library tests and
both adapter/hash tests pass, plus exact-toolchain Clippy `--bin transfer -D warnings`
without lint exceptions. The preserved whole-run smoke remains correctly labelled
Rust1.90/SMOKE; it is not physical evidence.
