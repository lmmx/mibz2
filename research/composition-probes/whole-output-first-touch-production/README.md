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

None yet.
