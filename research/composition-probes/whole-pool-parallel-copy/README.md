# Parallel whole-output assembly from borrowed input

Investigation `decoder-composition--whole-pool-parallel-copy`. The experiment asks whether
the existing parallel copiers can deliver the measured whole-block pool's advantage as one
ordinary owned `Vec<u8>`, including the cost of allocation, final shrinking, dispatch, checks,
joining and any fallback. The control is shipping `decode_parallel` on
`a17830b731fa80436a289085ddf49e9849e1b2a2`, including the compact handover in #3399. This is
a research branch. It changes no installed API or default.

## Evidence and hypothesis

The two earlier whole-output pool verdicts remain BLOCK. In particular,
[the #3340 readback](../../../frontier/deltas/2026-12-14-pool-adaptive-dispatch-readback.md)
shows why a size gate alone fails. Even above 8 MiB of compressed input the text ×8
costs 1.13–1.14 times the stream path at 10/20 threads. The single helper and reader
also constrained the older whole-output cell. The
[parallel copier screen](../../../frontier/deltas/2026-12-14-whole-output-parallel-placement-readback.md)
subsequently cut the 10-thread Wikidata API call to 51.8 ms. The
[whole-block lending experiment](../pool-lent-bzreader/README.md) found a separate pool
opportunity when the caller can consume in place. Neither measures this composition.
The December 8 ideal matrix is stale and its delivered-output factor used another contract.

The dispatch hypothesis is that independent block workers repay discovery and per-worker
Huffman state when many jobs are present per compressed byte. The scanner hands off many
blocks in that regime. Preserve the 8 MiB minimum from #3340 and require at least one
candidate per pool worker in a 512 KiB sample, taken as 16 equally spaced 32 KiB slices.
At the minimum size this projects at least 16 jobs per worker, four admission windows,
amortising startup and giving the decoder a chance to overlap the copiers. Keep the
shipping unpinned i9 predicate, nine workers from ten threads. No source filename,
expected output size or external index participates in dispatch. Sampling does not
establish a valid block or stream. The real finder and exact production chain must do so.

## Frozen development rule, before candidate data on 15 December 2026

* The previous measured lending gain supplies the oracle for trying a paid assembly.
  Test one architecture and at most one concrete repair of its dominant cost within 95
  active minutes, ending no later than 11:46 UTC. No aggregate feedback to tune a new
  gate. No timing result from the shared VM can establish or veto an i9 speedup.
* Test the actual worker and assembly bodies, including the compact symbols, with the
  route forced in tests independently of hardware. Require byte and error equality to
  the control on mixed-level and concatenated streams, truncations, corrupt headers,
  block and combined CRCs, trailing bytes, false candidates, empty members, long runs,
  epoch and copier boundaries. Test a bounded metadata fallback and pinned, forced,
  small, sparse and below-threshold refusals. Reject any mismatch, deadlock or unbounded
  growth, repair before further work. No new unsafe code.
* Check dispatch without tuning on the registered Wikidata file and an independent
  concatenated text ×8 guard (the old above-gate loss), plus synthetic high and low
  candidate densities. Include all measured selection costs and preserve refusal paths.
  A miss on the target is a recorded failed prediction. Correctness tests may generate
  additional inputs. Use the VM for build, differential, release-harness parity and
  smoke checks only, without speed claims.
* Proceed to a frozen paired physical transfer screen on success. One pin, up to 2400
  registered workstation seconds, no unreviewed execution or repeat. Preserve the
  release priority and exact-head sign-off. A screen pass calls for the normal production
  ownership and gates. No research branch alone authorises a default change.

## Implementation at a7253013ed2f36f3e0bc9886c3a879f553d2b56e

`stage.py` unpacks the shipping source and candidate from HEAD under `target/`. It
factors the unchanged pool constructor after discovery, installs `parallel_copy.rs`
as a child of `pooled` and adds two arms to the staged example. Both arms use the
same `whole` timing function as the control. `wp-pool` and `wp-stream` check which
route the candidate actually took and fail on mismatch. Neither can force its route.

* Nine short-lived finder threads first search disjoint stripes in the production
  finder's probe coordinates. At most 64 + stripe bytes / 1024 candidates are kept
  per stripe, checked after each 64 KiB chunk, so even input full of false magic
  cannot grow the results table past that cap. A chunk's scratch, the sampling
  vectors and nine workers' scratch are bounded. Each retained offset costs one
  u64, one u32 level and one result slot. Concatenating stripes briefly holds
  another copy of the offsets. No output size or index is trusted.
* The pool borrows the input. Each worker reads and decodes a block with the
  current compact handover. Only the existing `Walk` can advance the stream chain,
  check levels and combined CRCs, skip false candidates and reach exact EOF.
  Its blocks go to the shipped `whole::assemble` with the shipped shape, including
  the first reservation of four times input (minimum 1 MiB), doubling epochs,
  up to four copiers and the 16 MiB copier limit past one block. Allocation
  failure in this assembler has the same behaviour as in the control. No changes
  to spare-capacity writes, unsafe operations, decoder limits or the public API.
* Results and reusable buffers have the pool's respective 36-slot caps. The
  assembly returns a spent buffer only after its last piece. Its original worker
  is unknown, so use the shared LIFO with affinity off. Finder and decoder teams
  run in succession. Copiers and workers overlap as in production.
* No partial result escapes. Any refusal, invalid chain or advance of at least
  63 MiB (before the scanner's 64 MiB item limit) discards the private output
  and runs the original API. The halt guard wakes any worker waiting for
  admission, including after partial startup. All workers join and pool memory
  drops before fallback. Corruption late in a large stream can cost a second
  decode. Malformed-input correctness and resource bounds apply to both paths.

## Frozen physical transfer screen

The paired comparison is `bench/cooperative/bench-whole-pool-parallel-copy-i9.json`,
registration `f38493a42e95aecce565de03df523609e712a240afaf7a1a528859d4200f12c7`.
Use the reviewed green pin only after `score.py --carry PIN`. The control's production
sources equal the baseline named above. The candidate, staged sources and harness
must carry unchanged. `measure.prepare` builds the standard ab parent at the pin.
Both external arms use the same wrapper and the same staged release ab at that
pin. The first discarded warmup builds it. The cache key includes the commit and
toolchain. Each invocation checks the executable digest before exec. The timed
region excludes the wrapper and includes every API cost.

* Measured i9 unpinned, 4/10/20 threads requested. Preserve the #3340 files and
  above-gate text guard. `text-x8.bz2` is its original blob, the registered text
  member repeated eight times. The candidate must actually pool on Wikidata
  10/20T, and use the ordinary path elsewhere, including both text files. These
  controls pay for the real selection logic. No timing or route override.
* Two cooperative batches of eight paired rounds each, a discarded warmup per
  batch, 60-second settle probe, 2-second checks, 100 ms prespin, sysfs state.
  Rotate and reverse as in ab, paired by batch, global round, file and thread count.
  Expected 18–22 minutes including the first build, bounded at 1200 seconds per
  batch and 2400 total. Yield at complete batches, preserve release priority.
* Verify the final receipt and bundle SHA-256 first. Require exact plan, pin,
  roles and complete cooperative grid, valid checksums, machine and executable
  consistency, prescribed input and output hashes, successful runs, valid timed
  phases and bounded effort. Invalid or missing evidence cannot pass.
* Apply `bench/coop_decoder.geo_ci` to the 16 paired candidate/control ratios per
  cell. Report medians in ms and geometric means with 95% intervals. Primary
  outcome is **Wikidata 10T elapsed API time** including the complete returned Vec.
  Require its upper endpoint below one. A win elsewhere, including an A/A
  fluctuation, cannot establish the targeted gain. Report Wikidata GB/s from
  209,700,196 decoded bytes and the median API time.
* Also score full wall (file read, API, hash) across the entire grid. Apply
  PERFORMANCE-POLICY §2 rules 2 and 3 to **each** boundary. Include every control.
  Both text files count as text in `bench/primary_tradeoff.assess`. Flag any
  owner-reserved primary loss or random loss over 10% as OWNER. Defer a random
  loss over 5% without the same-thread 2× primary gain or the narrow ≤6%
  exception. This synthetic incompressible guard has lower weight than Wikidata
  and text but a loss still needs explicit reporting and justification.
* Report CPU point and interval for every cell, weigh at readback under §2d.
  Report peak RSS median growth and worst candidate minus smallest control in
  MiB. Growth over 10% is accepted by rule 4 with a substantial (≥5%, beyond
  noise) primary API gain, bounded allocation as above and at most 64 MiB
  worst measured growth across all cells. Otherwise flag it for weighing.
* SCREEN-PASS is evidence for a production port under the ordinary rules.
  No automatic production change. For a loss or inconclusive result preserve
  the verdict, explain the dominant cost where measured and decide whether
  a distinct repair merits a separate prospective registration. Never repeat
  this comparison to obtain a pass.

## Reproduction

Run from a clean checkout, with the SHA-checked Wikidata file installed as
`corpora/wikidata.bz2`. The test override exercises decision logic on systems
with the relevant kernels. Physical arms never use it.

```sh
p=research/composition-probes/whole-pool-parallel-copy
python3 "$p/stage.py" target/wp-check
cargo test --locked --manifest-path target/wp-check/Cargo.toml --lib pooled::parallel_copy::
WP_INPUT_ROOT="$PWD" cargo test --locked --manifest-path target/wp-check/Cargo.toml \
  --lib pooled::parallel_copy::tests::registered_corpus_parity -- --ignored --nocapture
python3 "$p/test_score.py"
python3 "$p/score.py" --carry "$(git rev-parse HEAD)"
# After verifying the final bundle's digest and extracting it
python3 "$p/score.py" "$BUNDLE_DIR" "$READY_PIN"
```

### Pre-execution amendment, 15 December 2026

Use **ce500eb327a04606b2acfa5d145e3aab217acb61** in place of the initial
implementation and registration **b39b82e601d0c0a12befba9279db4a7560c778157f5155fbfec4429ad0393102**
in place of the initial digest above. The initial pin received no physical run.
The only plan change is the candidate SHA. All outcomes, thresholds, controls,
comparison costs, workload choices and the single 2400-second budget stand.

An advance check is too late to bound speculative work on a corrupt Huffman
length table that can alternate updates for many bytes. The staged worker now
limits its reader to the scanner's actual `MAX_ITEM` from the byte containing
each candidate's first bit, including false candidates. Passing the prefix
through that endpoint keeps absolute offsets. A test exercises all eight bit
alignments before, at and after the cap. Another unwinds the consumer with a
worker at the admission window. Corpus parity now spans all registered counts.
Neither the shipped worker nor the public API changes on this branch.
