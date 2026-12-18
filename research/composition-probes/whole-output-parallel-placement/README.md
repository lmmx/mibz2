# decoder-composition--whole-output-parallel-placement

**Question.** Under `decode_parallel`'s whole-output contract (`&[u8] -> Vec<u8>`, verification
outside the timed region), does placing each decoded block at its final offset from several
copier threads beat the shipped single-reader first-touch assembly (#3294)? Each copier
first-touches and copies its own blocks; the reader only carves destinations in order and
recycles buffers. The question is asked on Wikidata x1/x4 at 10–20 threads on the i9, and
text and the guards must not regress consequentially.

**Why this, not the pool again.** #3340's readback (frozen BLOCK) found that on the i9,
Wikidata whole-output wall is about 91 ms per 210 MB, about 2.3 GB/s, with or without the
pool. That time is bound by producing fresh output, not by decoding. In the shipped
assembly, one helper thread takes every page fault and one reader thread does every copy.
This probe leaves the decoder (`StreamDecoder`) exactly as shipped, so it repeats neither
#3317's nor #3340's configuration.

**Evidence so far (session VM, 4 vCPU; diagnostic only, no i9 claim).**

- **Fresh-output production scales with threads.** `fault_scaling.rs`
  (`results/vm-fault-scaling.txt`), over 210 MiB of new capacity:

  | | 1 thread | 2 threads | 3 threads | 4 threads |
  |---|---|---|---|---|
  | fault + copy | 2.60 GB/s | 4.98 GB/s | 6.63 GB/s | 7.40 GB/s |
  | touch only | 3.05 GB/s | 4.98 GB/s | 7.20 GB/s | 8.49 GB/s |

  The one-thread rate is about the i9's observed whole-output ceiling.
- **The arms agree byte for byte.** `src/main.rs` runs the shipped `decode_parallel` and
  the placement assembler (`pN`, N copiers) in one binary, rounds alternating, and checks
  each output's length and fold outside the timed region.
- **4 threads on 4 vCPUs cannot show the effect, by construction.** Decoding is CPU-bound
  there: 733 ms of CPU against 209 ms of wall.
  (`results/vm-4vcpu-wikidata-x1-t4.jsonl`):
  - p3 measured 0.953 [0.908, 1.001] and p1 measured 1.111.
  - This regime is not the target.

**Next.** A production port in `src/whole.rs` under a production claim, with B5 tests and
Miri. Then a frozen §2c i9 screen: the candidate against the shipped first-touch body in
one ab build, Wikidata/text/random at 4/8/10/12/20 threads.

## Production candidate and §2c i9 screen

Claim `whole-output-parallel-placement-production`, branch `perf/whole-output-parallel-placement`.

**Status:** registration frozen before data (14 December 2026). No data of this screen exists.
The candidate pin and the recipe's `roles.candidate` are fixed in the commit that adds the
recipe, `bench/cooperative/bench-whole-output-placement-i9.json`.

### What ships

`decode_parallel` (and so Python's `mibz2.decompress` at more than one thread) assembles its
output through `src/whole.rs`, which works as follows:

- **The reader carves destinations.** It takes the blocks in order and carves each block's
  destination from the start of the epoch's spare capacity, in pieces of at most 1 MiB.
- **Copiers write them.** `copiers(available_parallelism)` scoped threads, `ceil(cpus / 5)`
  clamped to 2–4 (4 on the i9's 20 logical CPUs), each write a piece. The first write to a
  page takes its fault.
- **Buffers are recycled.** A block's buffer goes back to the decoder once its last piece is
  written (`Arc::into_inner`).
- **Sharing is bounded.** Blocks shared with copiers are bounded at 16 MiB past one block.
- **Epochs are unchanged.** As in #3294, the first is `max(4 × input, 1 MiB)`, the total then
  doubles, and `shrink_to_fit` runs at the end.

`StreamDecoder` is unchanged, and so are `BzReader`, `decode` and the streaming paths. The
one `unsafe` operation stays the epoch's `set_len`; its SAFETY argument is restated for
carved destinations. The copier count is the machine's and not `threads`, because
`src/lib.rs` is reserved by the parked #3047 and `Shape::for_input` keeps its signature.
`decode_parallel`'s doc comment in `lib.rs` is corrected once that reservation ends.

### §1: correctness and memory safety

- **B5.** One `unsafe` line, `out.set_len(len + n)` in `whole::assemble`.
  - **Invariant.** `n` is the length of the prefix carved from the spare capacity in order,
    with no gap (`split_at_mut` of the unwritten rest). Each carved destination is written in
    full, by a copier or by the reader. Every copier is joined by the epoch's
    `thread::scope` before `fill_epoch` returns, so `len..len + n` is initialised and no
    borrow remains.
  - **Tests.** `whole::b5`:
    - a 4000-case random sweep over tiny shapes, with 0–3 copiers, piece sizes 1–17,
      in-flight caps 0–59 and first epochs 0–39, crossing every piece, epoch and block
      boundary, with errors at every position;
    - a spent-buffer contract check: each block is given back at most once, only after it
      was yielded;
    - production policy tests;
    - Miri (`miri_whole_output_assembly`, Stacked Borrows and the race detector; CI's
      `miri.yml` runs it on `src/whole.rs` changes);
    - the real-decoder differential with corrupt-input error parity.
  - **Independent adversarial B5 review** is required before merge.
- **Byte-identical output.** Every run of both arms must carry its file's registered hash.
  Locally (4 vCPU) `mibz2-whole`, `mibz2-whole-firsttouch` and `mibz2-whole-append` agree on
  Wikidata (`a8830caee5c511a6`).
- **Bounded resources.**
  - **Threads.** `copiers` (at most 4) extra threads exist per epoch, replacing #3294's one
    helper.
  - **Memory held.** At most 16 MiB plus one block of decoded blocks are held by copiers.
  - **Reservation.** The output reservation is #3294's.

### §2c screen (frozen before data)

**Question.** On the i9, at the production head, is the placement assembly's public-API
return faster than #3294's first-touch assembly for `decode_parallel`? The question covers
representative thread counts, requires no primary loss outside rule 2's envelope at either
boundary, and asks what CPU and memory come with it.

**Recipe:** `bench/cooperative/bench-whole-output-placement-i9.json`, schema 2, purpose
`transfer-confirmation`, investigation `decoder-composition--whole-output-parallel-placement`.

- **Matched by construction.** Both arms come from one `ab` executable built at the pin, so
  they share decoder, kernels, plan, compiler and flags:
  - `mibz2-whole-firsttouch`, #3294's assembly verbatim through the public `StreamDecoder` API
    (the shipped reference);
  - `mibz2-whole`, the candidate's `decode_parallel`.

  The two arms also share the following:
  - the corpus bytes;
  - one fresh process per run;
  - the same `threads`, `--spread` and plan;
  - the same output contract: one owned `Vec<u8>`, hashed.

  The candidate runs up to 4 copier threads where the reference runs 1 helper. That is the
  production API's behaviour, and the CPU ratio charges it.
- **Boundaries.**
  - **Primary measure:** ab's `api_s` span (#3357), the public `decode_parallel` call from
    entry to return. Every production cost is inside it: allocation, faults, copies,
    `shrink_to_fit`.
  - **Also scored:** `wall`, which adds the identical file read and the hash of every
    output byte. A primary loss there that rule 2 does not accept is OWNER, so a loss hidden
    outside the API boundary cannot pass.
  - **Excluded:** nothing the call itself does.
- **Threads:** 2, 4, 8, 10, 12 and 20, with `--spread`. This is #3294's screen grid. 20 is
  the i9's `available_parallelism`, the default of a Python `decompress` call.
- **Files and hashes:** #3294's screen's.
  - Wikidata `a8830caee5c511a6` and text `fc777964fd9417b8` are primary.
  - random `bb2c86aa2b3fdab2` is a secondary guard.
- **Protocol:** #3294's. 2 batches × 8 paired rounds, 1 warmup, `--settle 2 --spread
  --prespin-ms 100 --sysfs-state`, a 60 s settle, and the same regime keys. `batch_seconds`
  1200, `budget_seconds` 2400, investigation budget 3000 s.
- **Dispatch** only at a pin where `git diff --quiet <candidate> <pin> -- src Cargo.toml
  Cargo.lock build.rs rust-toolchain.toml examples/ab.rs bench/coop_measure.py` holds.

**Scorer:** [`score.py`](score.py), with its tests in [`test_score.py`](test_score.py).
It uses #3294's pairing and statistics (candidate / reference, paired by batch and global
round, `coop_decoder.geo_ci`, n = 16). It adds no new threshold.

**Validity.** Any of the following makes the result INVALID, and nothing is concluded:
- `verify_grid` fails;
- a run's output hash is not its file's registered hash;
- a run has no `api_s` span;
- `plan.json` differs from the recipe;
- the pin fails the dispatch carry test;
- a batch is missing.

**Verdict,** checked in order (primary = Wikidata and text; a cell = file × threads):

1. **NOT-ESTABLISHED** if no primary cell's API interval lies wholly below 1 (§2 rule 1).
2. **OWNER** if `bench/primary_tradeoff.assess` (§2 rule 2, workload-weighted) returns
   `owner` on the primary cells at either boundary, API or wall.
3. **Secondary (`random`, API point estimate), §2 rule 3:**
   - above 1.10 at any thread count: OWNER;
   - in (1.05, 1.10]: DEFER, unless the best primary API gain at that thread count is at
     least twice the loss, or the narrow `random` exception holds;
   - at most 1.05: listed.
4. **§2d.** CPU is reported and weighed, never a verdict by itself.
5. **§2 rule 4.** VmHWM growth above 10% is accepted by rule when some primary cell is at
   least 5% faster beyond noise and the largest growth is at most 64 MiB. Otherwise the
   verdict is WEIGH-MEMORY.
6. Otherwise **SCREEN-PASS.**

A SCREEN-PASS does not merge by itself. Merge also requires the independent B5 review, CI
green at the exact head with Miri, and the §2c result recorded in a delta. Whatever the
outcome, a frozen pin is never rerun.
