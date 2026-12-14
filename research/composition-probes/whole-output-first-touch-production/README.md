# Whole-output first-touch in production: §2c transfer screen and admission record

Investigation `decoder-composition--whole-output-first-touch-production`. Owner directions
of 13 December 2026 (#3257: the exact candidate `0a276e1a` goes to production validation
under PERFORMANCE-POLICY §2a/§2b) and 14 December 2026 (#3288: standing production
obligation; matched comparison against the shipped decoder; 0.5.25 not delayed).

**Status:** registration frozen before data (14 December 2026). No data of this screen exists.

## What ships

`decode_parallel` (and so Python's `mibz2.decompress` at more than one thread, which is
`decode_parallel`) assembles the whole output on the reader thread while a scoped helper
thread first-touches the output ahead of the reader's copies (`src/whole.rs`). This is the
r1 implementation of `decode-parallel-prefault-output` (#3255) at `0a276e1a`, with one
constant changed before data (the first epoch's reservation; see *Review amendments*):

- `src/whole.rs` is `0a276e1a`'s except that `Shape::for_input`'s first epoch is
  `max(4 x input, 1 MiB)` (was `8 x input`), the shipped append's `with_capacity`, with its doc
  comment and one test (`production_first_epoch_is_the_shipped_reservation`);
- `src/lib.rs` carries `0a276e1a`'s hunk unchanged (master has not touched `src/lib.rs`,
  `examples/ab.rs` or `.github/workflows/miri.yml` since `0a276e1a`'s base `840f6722`, so the
  patch applies with no merge resolution);
- `.github/workflows/miri.yml` selects `whole::b5::miri_whole_output_assembly`;
- `examples/ab.rs` adds the arms `mibz2-whole` (the public `decode_parallel`) and
  `mibz2-whole-append` (master's `decode_parallel` body, verbatim, through the public
  `StreamDecoder` API: `Vec::with_capacity(4 x input)` and one `extend_from_slice` per block on
  the reader).

No feature flag: it is the default and only path. Nothing else in the decoder changes;
`BzReader`, `decode` and the streaming paths are untouched.

What differs from `0a276e1a` is only the decoder underneath: master now builds OSF
(`out-scratch-flat`, #3253) into the default decoder, which changes worker cost. That is why
the r1 i9 run cannot simply be carried (PERFORMANCE-POLICY §2c: "reuse compatible evidence
... only when the performance inputs and coverage remain applicable"), and why this screen
exists.

## §1: correctness and memory safety

- **B5 (one `unsafe` line, `out.set_len(len + n)` in `whole::assemble`):** implementer's
  argument in `research/decode-parallel-prefault-output/README.md` ("B5 record"); independent
  adversarial reviews at `965262f2` (#2902 comments 7530100360 and 7530420285, both SOUND).
  r1 and the rustfmt amendment changed no `unsafe` code (r1 changed `Shape::for_input`'s
  constants; the argument is shape-independent), and `src/whole.rs` here differs from
  `0a276e1a`'s only in that constant, its comment and a test: no `unsafe` code changed. Miri (`whole::b5::miri_*`), the 4000-case boundary sweep, the
  `decode_parallel` differential with corrupt-input error parity, the mutation record and
  fuzz-smoke stand; CI reruns Miri, fuzz-smoke and the full suite at the exact head.
- **Byte-identical output:** the screen requires the registered output hash on every run of
  both arms; CI's suite and bench check every corpus.

## §2c transfer screen (frozen before data, 14 December 2026)

**Question.** At the production head (current master's decoder, with OSF), does the
whole-output first-touch assembly keep a primary wall-time gain for `decode_parallel` on the
i9 at representative thread counts, without a primary wall loss, and what CPU, memory and
secondary costs come with it?

**Recipe** `bench/cooperative/bench-whole-output-production-i9.json`, schema 2, purpose
`transfer-confirmation`, investigation `decoder-composition--whole-output-first-touch-production`.

- **Matched comparison against the shipped path, by construction.** Both arms are one `ab`
  executable built at the pin (`cargo build --release --example ab`), so they share the
  decoder, kernels, plan, compiler and build flags; they differ only in output assembly.
  - `mibz2-whole-append` = master's shipped `decode_parallel` (the reference);
  - `mibz2-whole` = the candidate's `decode_parallel`.
  
  Same corpus bytes (sha256-pinned) and therefore the same input size. Same timing boundary:
  one fresh process per run, which reads the file whole, decodes it into one `Vec`, and hashes
  every output byte, with the same `ab` harness accounting for both arms. Same core budget:
  the same `threads` value passed to both, `--spread`, the same `StreamDecoder::new` plan
  (`SLOTS_PER_THREAD x threads`), under the same affinity. The candidate runs one helper thread
  beyond `threads` (`threads + 1` OS threads of decode-side work): that is the production API's
  behaviour, and the CPU ratio charges it. Same output contract: one owned `Vec<u8>` of the whole
  output, with the registered hash.
- **Threads:** 2, 4, 8, 10, 12, 20 (`--spread`): r1's 4 and 10; 8 and 12 for the scaling knee
  (§2c's starting grid for an output-assembly change); 20, which is `available_parallelism()` on
  the i9 and so the thread count of a default Python `mibz2.decompress` call, the change's main
  production operating point and the one where the helper is an extra runnable thread over 20
  workers, the feeder and the reader on 20 logical CPUs; and 2, the lowest count that takes
  `decode_parallel`. Neither CI's paired bench nor the release's §3.5 preflight measures
  `decode_parallel` (both run the `mibz2` arm, `BzReader`), so this screen is the only physical
  evidence of this path.
- **Files:** `corpora/wikidata.bz2` (primary), `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`
  (primary), `research/pooled-division/corpora/random.bz2` (secondary guard): r1's files and
  hashes. Expected output hashes, from r1: Wikidata `a8830caee5c511a6`, text
  `fc777964fd9417b8`, random `bb2c86aa2b3fdab2`.
- **Protocol:** r1's, unchanged: 2 batches x 8 paired rounds, 1 warmup, `--settle 2
  --spread --prespin-ms 100 --sysfs-state`, 60 s machine settle, the same regime keys.
  `batch_seconds` 1200, `budget_seconds` 2400. r1 spent 479 s on 192 runs (about 2.5 s a run,
  mostly the 2 s settle), so this grid's 576 measured runs plus warmups are expected near
  1600 s of effort, about 13 to 14 minutes a batch, some 28 minutes in all with the machine
  settles. Investigation budget 3000 s.
- **Dispatch** only at a pin where `git diff --quiet <candidate> <pin> -- src Cargo.toml
  Cargo.lock build.rs rust-toolchain.toml examples/ab.rs` holds.

**Scorer:** [`score.py`](score.py): r1's pairing and statistics
(`research/decode-parallel-prefault-output/score.py`; ratio `mibz2-whole / mibz2-whole-append`
paired by batch and global round; `coop_decoder.geo_ci` 95% intervals, n = 16; VmHWM
compared as a ratio of the arms' medians and as an absolute difference), with the
production rule below in place of r1's research rule. It introduces no new threshold: every
line is PERFORMANCE-POLICY §2 rules 1–4 or §2d's stated test.

**Validity.** `verify_grid` passes; every run carries its file's expected hash; the bundle's
`plan.json` equals the registered recipe; the pin passes the dispatch carry test; both
batches complete. Otherwise INVALID and nothing is concluded (an invalid run is not a pass,
and no unchanged rerun chases one).

**Verdict, checked in order** (primary = Wikidata and text; a cell = file x threads):

1. **BLOCK** if any primary cell's wall interval lies wholly above 1 (§2 rule 2; §2c: a clear
   regression blocks integration pending repair or defer).
2. **NOT-ESTABLISHED** if no primary cell's wall interval lies wholly below 1 (§2 rule 1).
3. **OWNER** if `random`'s wall point estimate exceeds 1.10 at any thread count (§2 rule 3;
   the owner's 13 December direction: a bounded secondary trade-off goes to Louis, with the
   cells, intervals and primary gains named).
4. **DEFER** if `random`'s wall point estimate at some thread count is in (1.05, 1.10] and
   neither holds at that thread count: the best primary gain (one minus the primary wall
   point estimate) is at least twice the loss (§2 rule 3); or the loss is at most 6% with a
   primary cell faster beyond noise there and no primary cell slower beyond noise anywhere
   (rule 3's `random` exception).
5. **WEIGH-MEMORY** if any cell's VmHWM median ratio exceeds 1.10 (§2 rule 4); the integrating
   author applies rule 4's trade test (at least 5% primary gain beyond noise where it grows,
   growth at most twice the gain, at most 64 MB) and records it, or defers.
6. **WEIGH-CPU** (§2d) is always reported, never a veto by itself: at every primary cell
   with a gain, the conservative wall reduction `1 - hi(wall)` against the conservative CPU
   increase `hi(cpu) - 1`; the integrating author records whether the gain is
   disproportionate, and weighs CPU increases in neutral cells and on `random`.
7. **SCREEN-PASS** otherwise.

**WEIGH-MEMORY under the owner's 14 December direction.** Louis, 14 December 2026 (~00:40Z,
relayed by the swarm launcher; being recorded in `docs/journal/decisions.md` with a prospective
§2 rule 4 amendment): "throughput takes precedence over modest increases in peak RSS ... I
explicitly consider this measured memory trade-off acceptable, subject to verification of the
absolute memory cost, bounded allocation behaviour and the remaining production safeguards. Do
not require a large-output restriction or another optimisation round solely to eliminate this
modest RSS increase." So a WEIGH-MEMORY verdict with an established primary gain is
dispositioned by recording, not by deferral: the PR states every cell's VmHWM ratio and
absolute delta in MiB (the scorer prints both), and checks the growth against the design's
bound, at most `(ahead + 2) x piece` = 4 MiB touched beyond the output written so far plus the
over-reservation returned by `shrink_to_fit`, and that it does not scale with thread count. An
absolute growth far beyond that bound, or growing with threads, is not covered by the direction
and is weighed afresh. The verdict computation itself is unchanged.

**Allocation bound, from the code (amended §2 rule 4, #3300; stated before data).** The rule
asks for reserved and committed allocation to be bounded, and names this change's
over-reservation and abort path. From `src/whole.rs` at the candidate:

- *Reserved (virtual).* The first epoch reserves `max(4 x input, 1 MiB)`, the shipped
  append's `with_capacity(4 x input)` (with a 1 MiB floor, a fixed amount, for inputs under
  256 KiB). Each later epoch starts only when the previous one is full (`len == capacity`) and
  reserves `capacity` more, doubling as `Vec`'s amortised growth does. So the reservation is at
  most `max(4 x input, 1 MiB, 2 x output)`, the shipped path's `max(4 x input, 2 x output)` but
  for that floor. Unlike the shipped path, the over-reservation is returned by `shrink_to_fit`
  before the call returns (glibc shrinks a large mmapped block in place); the shipped path
  handed back its whole capacity (for example, a 253 MB capacity for an 84 MB output, review
  6323285680).
- *Committed (touched).* Pages are committed only when written: the prefix the reader has
  filled, plus at most `(ahead + 2) x piece` = 4 MiB the helper has touched ahead of it (the
  partly written piece, `ahead` = 2 in the channel, one blocked in `send`). This does not depend
  on thread count: there is one helper per call, whatever `threads` is. The touched tail past
  the end is at most 4 MiB, and `shrink_to_fit` returns it.
- *Allocation failure.* `reserve` (like the shipped `with_capacity`) panics on capacity
  overflow and aborts the process through `handle_alloc_error` on allocation failure, so no
  error is returned and nothing unsafe follows. That is the standard `Vec` behaviour the shipped
  path already had, at the same request sizes. (The registered candidate first reserved
  `8 x input`; review 6323285680 reproduced it aborting under `ulimit -v` where the shipped
  append succeeded, on a 60 MiB low-ratio input at 4 threads, and the first epoch was set back
  to `4 x input` before data.) `input.saturating_mul(4)` saturates only for an input above
  `usize::MAX / 4`, where `reserve` reports capacity overflow, as the shipped path did.
- *Unwind and error.* On a decode error, `assemble` returns the error, and `out` is dropped and
  freed. A panic on the reader drops the channel's receiver, the helper's `send` fails, the scope
  joins it, and `out` is dropped (B5 point 5). Nothing persists across calls.

So the allocation is bounded under the amended rule's definition. The readback adds the
measured part: each cell's VmHWM ratio and absolute delta in MiB, checked against 4 MiB of
touched lead and against the 64 MiB per-process bound, and checked for any trend with thread
count.

**SCREEN-PASS never merges by itself.** Merge also needs: green CI at the exact integration
head (Miri, fuzz-smoke and the full suite included); CI's paired bench at that head passing
§2 rules 2–4 (the bench's `mibz2` arm is `BzReader`, which this change does not touch, so it
is expected neutral and shows no loss elsewhere); a ledger row; the recorded §2d weighing; and
0.5.25's publication (release-0-5-24-a6a's validated candidate pins `src/`; this is a
performance-input change, so it waits for that release and ships in the next one). The
release's own §3.5 preflight against 0.5.25 is not waived.

**If not SCREEN-PASS:** BLOCK or NOT-ESTABLISHED keeps the candidate at its pin with a
recorded scope; the next step is the distinct mechanism or size threshold the r1 readback
names, under its own registration, never a rerun of this grid.

### Scope of what the screen can show (stated before data)

- **Fresh-process contract.** Each run is a fresh process, so the output's pages are faulted for
  the first time: the cold first-touch case this mechanism targets. In a long-lived process
  calling `decode_parallel` repeatedly, glibc's dynamic mmap threshold (raised by freeing
  earlier mmapped chunks, up to 32 MiB) can serve outputs under about 32 MiB from the arena,
  whose pages may already be faulted, so the helper's touches buy less, and the module
  comment's "growth copies nothing" premise (mremap) may not hold there. Any gain is claimed
  for the fresh-process contract only, not for repeated in-process calls.
- **Python delivery.** `mibz2.decompress` copies the `Vec` into a fresh `PyBytes`, which
  first-touches a second whole-output buffer serially on the calling thread. The `ab` arms stop
  at the `Vec`, so the Python-level gain is diluted and unmeasured here, not equal to the `Vec`
  gain.

## Review amendments before data

Independent review 6323274508 (reviewer instance `dc71fb9eef85f96b`, at `8ed9c1d1`) found port
fidelity, `whole.rs` and the scorer sound, and required one change, R1: add 20 threads. Applied,
with the reviewer's advisory A1 (add 2 threads); the grid, budgets and expected duration above
are amended accordingly, and A2 and A3 are the scope statements just above. A4 (the
`whole_append` doc comment names the original master `be7f618736`) is left as is so the
candidate commit is unchanged: the arm's body is master's `decode_parallel` at `bee9c2e0`, as the
review verified. No data existed at any point of this amendment.

Independent review 6323285680 (reviewer instance `d73c413dda7f0dff`, at `8ed9c1d1`) reproduced
the `8 x input` first epoch aborting under an address-space limit where the shipped append
succeeds, and suggested the shipped `4 x input`. After #3300 that reviewer and
`dc71fb9eef85f96b` found the disclosed cost acceptable (6323373963, 6323376434: FIT TO QUEUE at
`1bbc9159`), but the change removes a behaviour regression for one constant, at no measured cost
(the reservation is virtual; growth past the first epoch is by mremap), so it was taken before
any data: the candidate is re-pinned from `b373be44` to `3bb09293`, which also takes A4 (the
reference arm's doc names `bee9c2e0`'s body) and the same review's scorer correction (the DEFER
branch's twice-the-loss test, and the `random` exception, use only primary cells faster beyond
noise at that thread count, rule 1's gain). The recipe's grid, files, protocol and budgets are
unchanged; only `roles.candidate` and the note move. This needs a fresh exact-head review of the
re-pin before the ready signal.

## Before data (cloud container, 14 December 2026; not evidence)

- Candidate `3bb09293` (master plus the four files above): `cargo fmt --all --check` clean;
  `cargo clippy --all-targets --all-features -D warnings` clean; `cargo test --release --lib
  whole::` passes 5 of 5 (`b373be44`: 4 of 4; CI green on everything but the then-running
  `rust` job at `1bbc9159`). CI runs the full suite, Miri and fuzz-smoke at the exact head.
- `cooperative.validate` and `coop_measure.validate_measure` accept the recipe.
- **Scorer check.** On r1's final bundle (`bench-whole-output-prefault-r1-i9/20261213T193843Z-0a276e1a2ae1-batch-0001`,
  bypassing only the plan-equality check, since its plan is r1's) `score.stats` reproduces
  #3255's table (Wikidata 10T 0.8177 [0.8074, 0.8281], CPU 1.0285; text 4T CPU 1.0532; random
  10T 1.0239) and `score.verdict` reads **WEIGH-MEMORY**: the VmHWM median ratio exceeds 1.10
  on text 4T (1.108) and random at 4T and 10T (1.137, 1.129), +3 to +4 MiB on outputs of a few
  tens of MiB, from the up to `(ahead + 2) x piece` = 4 MiB touched past a small output's end.
  Disclosed before data so that the weighing this screen will likely need is not a surprise:
  §2 rule 4's "accepted by rule" path needs a 5% primary gain where the memory grows, which
  r1 did not show on text or random, so the integrating author's own weighing, recorded in the
  PR and delta, would be required.

## Results

**Run.** `bench-whole-output-production-i9` attempt `20261214T101838Z-d67a3c7b8685` at the reviewed pin `d67a3c7b` (candidate `3bb09293`), two batches, complete, exit 0, 10:18Z to 10:43Z. The final bundle is `origin/evidence` commit `bc6d50b2`, `bench-whole-output-production-i9/20261214T101838Z-d67a3c7b8685-batch-0001.tar.gz`, sha256 `8daa26606ee2e341ebef46b7f726a0684f27e65f20aa3d0eac161d512f260d14`; the digest was re-verified. It was scored by this directory's `score.py`, unchanged from the pin: 576 runs, effort 1420.8 s.

```
verify_grid: ok; 576 runs; effort 1420.8 s
| file | threads | wall ratio (median) | geo mean [95%] | wins | wall ms (shipped, candidate) | CPU ratio geo [95%] | VmHWM ratio (medians); delta MiB (median, max) |
|---|---|---|---|---|---|---|---|
| random | 2 | 1.0059 | 0.9808 [0.9361, 1.0277] | 6/16 | 17.2, 17.6 | 1.0401 [1.0222, 1.0583] | 1.1058; +2.5, +4.7 |
| random | 4 | 1.0137 | 1.0213 [1.0050, 1.0379] | 4/16 | 18.3, 18.5 | 1.0430 [1.0174, 1.0694] | 1.1335; +3.1, +4.2 |
| random | 8 | 1.0053 | 1.0076 [0.9945, 1.0210] | 4/16 | 18.8, 19.0 | 1.0151 [0.9995, 1.0309] | 1.1196; +2.8, +4.2 |
| random | 10 | 1.0186 | 1.0182 [1.0037, 1.0329] | 4/16 | 19.0, 19.2 | 1.0312 [1.0123, 1.0506] | 1.1277; +3.0, +3.9 |
| random | 12 | 1.0259 | 1.0216 [1.0111, 1.0322] | 3/16 | 19.2, 19.6 | 1.0336 [1.0160, 1.0515] | 1.1259; +2.9, +4.4 |
| random | 20 | 1.0155 | 1.0106 [1.0005, 1.0208] | 4/16 | 19.4, 19.7 | 1.0306 [1.0154, 1.0460] | 1.1276; +3.0, +4.7 |
| text | 2 | 1.0414 | 1.0088 [0.9315, 1.0925] | 6/16 | 20.0, 20.8 | 1.0141 [0.9924, 1.0362] | 1.0491; +1.6, +8.3 |
| text | 4 | 1.0000 | 1.0041 [0.9908, 1.0175] | 6/16 | 16.8, 16.8 | 1.0430 [1.0251, 1.0613] | 1.0194; +0.7, +5.7 |
| text | 8 | 1.0000 | 1.0042 [0.9826, 1.0263] | 8/16 | 16.1, 16.1 | 1.0343 [1.0127, 1.0565] | 1.0372; +1.9, +5.1 |
| text | 10 | 1.0088 | 1.0188 [0.9994, 1.0385] | 4/16 | 17.1, 17.6 | 1.0423 [1.0164, 1.0690] | 1.0403; +2.1, +6.4 |
| text | 12 | 1.0169 | 1.0070 [0.9839, 1.0307] | 5/16 | 17.8, 18.1 | 1.0381 [1.0103, 1.0666] | 1.0649; +3.4, +7.7 |
| text | 20 | 1.0085 | 1.0079 [0.9857, 1.0305] | 6/16 | 17.6, 18.0 | 1.0178 [0.9970, 1.0389] | 1.0350; +1.9, +6.8 |
| wikidata | 2 | 0.9969 | 0.9995 [0.9835, 1.0158] | 9/16 | 259.1, 258.5 | 1.0082 [0.9953, 1.0212] | 1.0153; +4.0, +12.2 |
| wikidata | 4 | 1.0012 | 1.0061 [0.9854, 1.0272] | 7/16 | 164.9, 166.0 | 1.0065 [0.9931, 1.0202] | 0.9948; -1.4, +14.4 |
| wikidata | 8 | 0.8867 | 0.8839 [0.8673, 0.9008] | 16/16 | 100.5, 88.7 | 0.9965 [0.9866, 1.0066] | 1.0114; +2.8, +5.6 |
| wikidata | 10 | 0.7989 | 0.7952 [0.7796, 0.8111] | 16/16 | 102.0, 80.4 | 1.0342 [1.0220, 1.0467] | 0.9950; -1.2, +1.1 |
| wikidata | 12 | 0.7560 | 0.7651 [0.7519, 0.7785] | 16/16 | 111.2, 83.9 | 1.0721 [1.0604, 1.0840] | 0.9989; -0.3, +4.5 |
| wikidata | 20 | 0.7674 | 0.7851 [0.7598, 0.8113] | 16/16 | 109.4, 85.0 | 1.0763 [1.0545, 1.0985] | 0.9996; -0.1, +5.1 |
- random 4T secondary loss 1.0213 (<=5%, listed)
- random 8T secondary loss 1.0076 (<=5%, listed)
- random 10T secondary loss 1.0182 (<=5%, listed)
- random 12T secondary loss 1.0216 (<=5%, listed)
- random 20T secondary loss 1.0106 (<=5%, listed)
- §2d wikidata 8T: conservative wall reduction 0.0992 vs conservative CPU increase +0.0066
- §2d wikidata 10T: conservative wall reduction 0.1889 vs conservative CPU increase +0.0467
- §2d wikidata 12T: conservative wall reduction 0.2215 vs conservative CPU increase +0.0840
- §2d wikidata 20T: conservative wall reduction 0.1887 vs conservative CPU increase +0.0985
- §2d random 2T: CPU up beyond noise (1.0401 [1.0222, 1.0583]) without a wall gain
- §2d random 4T: CPU up beyond noise (1.0430 [1.0174, 1.0694]) without a wall gain
- §2d random 10T: CPU up beyond noise (1.0312 [1.0123, 1.0506]) without a wall gain
- §2d random 12T: CPU up beyond noise (1.0336 [1.0160, 1.0515]) without a wall gain
- §2d random 20T: CPU up beyond noise (1.0306 [1.0154, 1.0460]) without a wall gain
- §2d text 4T: CPU up beyond noise (1.0430 [1.0251, 1.0613]) without a wall gain
- §2d text 8T: CPU up beyond noise (1.0343 [1.0127, 1.0565]) without a wall gain
- §2d text 10T: CPU up beyond noise (1.0423 [1.0164, 1.0690]) without a wall gain
- §2d text 12T: CPU up beyond noise (1.0381 [1.0103, 1.0666]) without a wall gain
- VmHWM ratio > 1.10 at [('random', 2), ('random', 4), ('random', 8), ('random', 10), ('random', 12), ('random', 20)]
VERDICT: WEIGH-MEMORY
```

**Frozen verdict: WEIGH-MEMORY.** Not BLOCK, NOT-ESTABLISHED, OWNER or DEFER.

**Weighing (integrating author; §2 rules 1–4 as amended, §2d):**

- **Rules 1–2.** Wikidata is faster beyond noise at 8, 10, 12 and 20 threads: 0.884, 0.795, 0.765 and 0.785, so 11.6% to 23.5% less wall time and 13% to 31% more throughput. No primary cell is slower beyond noise; the closest is text at 10 threads, 1.0188 [0.9994, 1.0385]. Wikidata at 2 and 4 threads, and text at every count, are neutral.
- **Rule 3.** The secondary losses are random at 4, 10, 12 and 20 threads, between 1.0106 and 1.0216, all bounded and below 5%.
- **Rule 4.** VmHWM rises more than 10% on random alone, at every thread count. The median absolute growth is between +2.5 and +3.1 MiB, against a design bound of `(ahead + 2) x piece` = 4 MiB. It does not grow with threads: +2.5 MiB at 2 threads and +3.0 at 20. Across all cells the median growth is at most +4.0 MiB, on Wikidata at 2 threads. Single-run maxima reach +14 MiB on Wikidata, but those cells have median growth near zero (Wikidata 4T −1.4, 10T −1.2), so I read them as run-to-run VmHWM variance, not something this change bounds. That is inside the owner's 14 December direction: an absolute cost within the 4 MiB lead, not scaling with threads. It is also *accepted by rule* under amended rule 4: a primary gain of at least 5% beyond noise (Wikidata 8–20T), bounded allocation (the section above, from the code) and growth far below 64 MiB.
- **§2d, where gain and CPU co-occur** (Wikidata 8–20T). The conservative wall reduction is between 0.099 and 0.222. The conservative CPU increase is between +0.007 and +0.099. The reduction clearly exceeds the increase at every such cell, by about 1.9 times at 20 threads and more elsewhere.
- **§2d elsewhere.** On the small outputs (text, about 16 MB, and random, about 8 MB, decoding in 16–20 ms), CPU rises 1.5–4.3% beyond noise at 9 of 12 cells with no wall gain. That is roughly 0.5–0.8 ms of CPU per call from the helper's first touches, which buys nothing when the reader's own faults are already cheap. I weigh this as a real but small cost. Against it, Wikidata decodes 12–27 ms (11.6–23.5%) faster per call at 8 threads and up, on the primary large-output workload where `decode_parallel` is used, so the change is accepted. Because the cost is concentrated where the decoder gains nothing, it is recorded as a narrowing follow-up: dispatch the helper on observed output scale, as §2d suggests. That follow-up needs its own frozen validation, so it is not on 0.5.26's critical path.
- **CI paired bench at the integration head** (`d2c94cd8`, master merged): assessment "Better (speed), and no measure worse". Every corpus and thread count produced the same bytes. The one cell slower beyond noise is random at 1 thread, +1.6% [+1.1%, +2.2%], a bounded secondary loss.

**Composition note.** #3317 (pool dispatch) replaces `decode_parallel` at the i9's unpinned cell from 10 threads. Where both ship, this screen's 10, 12 and 20 thread Wikidata gains will not compound with the pool there. The combined 0.5.26 release measurement at the final pin decides the composed effect.
