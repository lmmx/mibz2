# decode-parallel-prefault-output: the whole-output first-touch helper in `decode_parallel`, on the i9

> **Record only (13 December 2026).** This README and `score.py` are on master as the investigation's
> record. The implementation (`src/whole.rs`, `examples/ab.rs` arms, Miri selection) and both
> recipes were never merged. They stay at #3247's head
> 0a276e1a2ae1f0aa5fe681b0208c5b857f87f5e1 (branch `claude/whole-output-prefault-r1`), and the r0
> recipe is also at #2837's head 200ea4b8. Rescue r1 read short of PASS (below), so the rescue is
> spent and the change is not adopted.

Claim `decode-parallel-prefault-output`. The production port of the VM probe's p8x2 assembly
(research/composition-probes/whole-output-prefault, ROOM at 0.931 of shipped wall on the
session VM) into `src/whole.rs`, called by `decode_parallel` (and so Python `decompress` at
threads > 1). This record holds the B5 safety record and the frozen i9 registration. Results
are appended below the registration; nothing above them changes after the first batch.

## The change

`decode_parallel` used to append every block on the reader thread with `extend_from_slice`
into `Vec::with_capacity(4 x input)`, so each output page's first-touch fault and kernel zero
fill ran serially on the reader. Now (`src/whole.rs`, `assemble`):

- the output is reserved in epochs of spare capacity: the first `max(8 x input, 1 MiB)`, then
  doubling the total (glibc grows a large allocation by mremap; dead-ends row 50);
- within an epoch, a scoped helper thread writes one byte per 4 KiB page of the spare capacity
  in 8 MiB pieces and hands each piece over a `sync_channel(2)`, so at most 2 pieces wait
  touched ahead of the reader;
- the reader copies each block into the pieces in order (`write_into`, a safe loop that
  compiles to `memcpy`; `write_copy_of_slice` is not stable at the crate's MSRV 1.80);
- one `Vec::set_len` per epoch makes the written prefix part of the output; `shrink_to_fit`
  returns the over-reservation at the end.

Departures from the probe, stated: (1) the first epoch's floor is 1 MiB, not 16 MiB, so a
small input does not touch 16 MiB of pages it will not use (inputs above 2 MiB are sized
exactly as the probe's); (2) a safe copy loop in place of `write_copy_of_slice` (MSRV). The
non-temporal-copy arm named in the claim's question is **not** built here: it needs further
`unsafe` (stream intrinsics) and its own B5 record, and it is only worth building if this arm
shows the reader's copy, not the faults, is what remains on the i9. It is the named next step
after this screen.

## B5 record (implementer's part)

**Unsafe surface:** one line, `unsafe { out.set_len(len + n) }` in `whole::assemble`. Nothing
else in the module is `unsafe`; the hand-over of pieces between threads is safe code
(`chunks_mut` borrows moved through a channel inside `std::thread::scope`).

**Safety argument (proof scope: `whole::assemble` and `fill_epoch` as written; the decoder's
blocks are opaque `Vec<u8>`):** `set_len(len + n)` is sound iff `len + n <= capacity` and the
elements `len..len + n` are initialised.

1. `fill_epoch` is given `spare = out.spare_capacity_mut()`, which is the allocation's
   elements `len..capacity`. The borrow is exclusive and ends when `fill_epoch` returns; the
   helper thread holding sub-borrows is joined by `std::thread::scope` before that.
2. The helper iterates `spare.chunks_mut(piece)`: consecutive, disjoint, covering pieces in
   address order, and sends each over one `sync_channel` (single sender, FIFO). So the
   reader's k-th `recv` returns the k-th piece, `spare[(k-1)·piece .. min(k·piece, len)]`.
3. The reader writes only through `cur`, the unwritten suffix of the current piece: it starts
   as the whole piece, and each step writes `cur[..k]` fully (`write_into` writes every element
   of `dst[..src.len()]`, and here `dst.len() == src.len() == k`) and sets `cur` to `cur[k..]`.
   It takes the next piece only when `cur` is empty. `written` increases by exactly each `k`.
4. By 2 and 3, `written` equals the length of a prefix of `spare` every element of which has
   been written, so `written <= spare.len() = capacity - len`, and elements `len..len+written`
   of `out` are initialised. `n` is `written`. (The helper's own writes of one zero byte per
   page also initialise bytes, ahead of the reader; the argument does not depend on them.)
5. Errors, the end of output and a full epoch all leave through the same `(written, end)`
   return; a panic on the reader unwinds through the scope (dropping `rx` unblocks the helper's
   `send`) and never reaches `set_len`.

**Tests (all on this branch):**

- `whole::b5::assembles_every_boundary`: 4000 random cases of tiny shapes (first epoch 0..39
  bytes, pieces 0..17, ahead 0..3, page stride 1..6) over 0..11 blocks of 0..100 bytes,
  position-distinct bytes, against the concatenation; capacity shrunk to length; each spent
  buffer given back is the previous block; an error injected at every block position is
  returned.
- `whole::b5::production_shape_small_and_across_a_piece`: production's shape over empty,
  tiny and multi-piece (up to 9 MiB blocks) outputs.
- `whole::b5::miri_whole_output_assembly` (selected in `.github/workflows/miri.yml`): 60 cases
  under Miri (Stacked Borrows, data-race detector). Passed locally (nightly 2026-12-07,
  80 s). **Negative control:** with `set_len(len + n + 1)` Miri stops on "unsafe
  precondition(s) violated: Vec::set_len requires that new_len <= capacity()".
- `whole::b5::decode_parallel_differential_on_tiny_shapes`: the real parallel decoder at 1
  and 3 threads through four shapes (one-byte pieces with rendezvous hand-over, page-sized,
  64 KiB, production) on a two-stream, multi-block input, byte-equal to `mibz2::decode`; and
  on a corrupted input the same error kind and block as the sequential decode.
- **Mutation:** 7 non-equivalent hand mutants of `whole.rs` (set_len + 1, `written` short by
  one, `carry_at` skips a byte, `carry_at` not reset, a byte dropped from each copy, a full
  epoch taken as the end, no shrink) are all killed by `whole::b5`. Two equivalent mutants
  survive, as they must.
- **Fuzz:** `examples/fuzz.rs` pipeline mode (it includes `decode_parallel` through the
  default plan and the 3x3 pipelined plan) 120 s seed 1, 2115 cases, 0 failures; classic mode
  60 s seed 2, 0 failures. CI's fuzz-smoke runs both on every decoder change.

**Independent adversarial review:** required (RULES B5), not yet done. The reviewer should
attack points 2-5 above, the epoch arithmetic (`reserve(capacity)` when full), the hand-over
under unwinding, and whether the extra peak memory is bounded as stated.

## Registration (frozen before any physical data, 8 December 2026)

`bench/cooperative/bench-whole-output-prefault-i9.json`, schema 2, purpose
`comparative-development`, investigation `decode-parallel-prefault-output`. A transfer
screen before merge (PERFORMANCE-POLICY §2c: output assembly on a default path); it does not
replace §1-2 acceptance.

- **One executable.** `prepare` builds `ab` at the dispatched pin. Arms, registered order:
  `mibz2-whole-append` (reference: master be7f618736's `decode_parallel` assembly reproduced
  through the public API in `examples/ab.rs`, `whole_append`; the decoder is the same code)
  and `mibz2-whole` (`mibz2::decode_parallel` with this change). Both read the file whole
  and hash the returned `Vec`, so wall includes the file read, equally.
- **Threads:** 4 and 10, `--spread` (10 = one CPU on each of the i9-10900K's ten cores). The
  helper is one more thread inside that affinity, which is the conservative case.
- **Files:** `corpora/wikidata.bz2` (primary; Wikidata x1, 209.7 MB out, the same pinned file
  as `bench-pooled-division-i9`), the guards `text` (A6b probe copy) and `random`
  (pooled-division copy). SHA-256 pinned in the plan.
- **Grid:** 2 batches of 8 global rounds (8 = 4 x 2 arms, balanced by `ab`'s
  rotate-and-reverse order), 1 discarded warmup per batch, `--settle 2 --spread --prespin-ms
  100 --sysfs-state`, 60 s settle before each batch. `batch_seconds` 600, `budget_seconds`
  1200, `investigation_budget_seconds` 2400. Expected about 12 minutes.
- **Exactness:** every run of every arm on a file has one output hash (`verify_grid`); any
  mismatch is VOID.

**Decision rule (paired by global round; `bench/coop_decoder.py` geo_ci for intervals):**

- **STOP** (dead-ends row scoped to whole-output first-touch on bare metal): Wikidata at 10
  threads, paired median wall ratio `mibz2-whole / mibz2-whole-append` above 0.98.
- **PASS** (adopt, merge under the gates once B5's review is resolved): Wikidata at 10
  threads ratio at most 0.98 with the 95% interval's upper end below 1; Wikidata at 4 threads
  no loss beyond noise (interval's lower end at most 1); CPU ratio at most 1.02 on Wikidata at
  both thread counts; peak RSS at most +48 MiB on every cell; guards (text, random at 4 and
  10) wall point estimate at most 1.05 (§2 rule 3).
- **Otherwise REPAIR:** the primary gain holds but a guard, CPU or memory bound fails: one
  distinct, justified rescue (for example a size threshold under which the old append runs),
  registered before its data; not a rerun of this grid.

Wikidata x1, not x4 (the claim's stop test names x4): cooperative `measure` plans pin
in-repository-addressable corpora by SHA-256 and the x4 file is not one. x1's output is 210 MB,
so the append is still 51 k fresh pages on the reader; the verdict is about x1.

## Results: bench-whole-output-prefault-i9 at 200ea4b8 (8 December 2026) — REPAIR

Attempt `bench-whole-output-prefault-i9/20261208T122547Z-200ea4b8f318` on the i9, exit 0, 2/2
batches, final bundle `...-batch-0001.tar.gz` (sha256 `ddbfb6df2622...`, matches its receipt;
batch 0's bundle `b20c85091d2d...` likewise, and its `batch-0000.json` is byte-identical to the
copy in the final bundle). Candidate role 9320eb2c, head 200ea4b8. `coop_measure.verify_grid`
against the plan at 200ea4b8 passes: 192 runs, every cell in registered order, all `success`,
one output hash per file (`a8830caee5c511a6` Wikidata, `fc777964fd9417b8` text,
`bb2c86aa2b3fdab2` random), effort 479 s within the 1200 s budget.

Paired by (batch, global round), 16 pairs per cell; ratio `mibz2-whole / mibz2-whole-append`;
geometric mean with `coop_decoder.geo_ci`'s 95% interval; CPU is process utime+stime; RSS is
the median VmHWM.

| file | threads | wall ratio (median) | geo mean [95%] | wins | wall ms (append, whole) | CPU ratio geo [95%] | VmHWM delta (median, max) |
|---|---|---|---|---|---|---|---|
| Wikidata x1 | 10 | **0.8891** | 0.8931 [0.8826, 0.9037] | 16/16 | 96.5, 85.4 | **1.0948** [1.0883, 1.1014] | +10.0, +10.8 MiB |
| Wikidata x1 | 4 | 1.0654 | **1.0641 [1.0381, 1.0907]** | 0/16 | 159.9, 168.9 | **1.0250** [1.0168, 1.0333] | +25.0, +39.4 MiB |
| text | 10 | 0.9940 | 0.9910 [0.9816, 1.0003] | 9/16 | 16.8, 16.6 | 1.0002 | +7.3, +9.5 MiB |
| text | 4 | 0.9940 | 1.0020 [0.9803, 1.0242] | 8/16 | 16.6, 16.4 | 1.0105 | +4.2, +5.3 MiB |
| random | 10 | 1.0270 | 1.0242 [1.0132, 1.0354] | 2/16 | 18.8, 19.3 | 1.0986 | +13.3, +14.1 MiB |
| random | 4 | 1.0247 | 1.0275 [1.0159, 1.0392] | 1/16 | 18.1, 18.6 | 1.0958 | +13.6, +15.5 MiB |

**Verdict under the frozen rule: REPAIR.** Not STOP: Wikidata at 10 threads is 0.889, its
interval wholly below 0.98. Not PASS: Wikidata at 4 threads loses (interval's lower end 1.038
> 1), and CPU exceeds 1.02 on Wikidata at both thread counts (1.095 at 10, 1.025 at 4). Memory
(at most +39.4 MiB against +48) and the guards' wall (at most 1.027 against 1.05) pass. So the
primary gain holds and a CPU bound (and the 4-thread no-loss condition) fails: one distinct,
justified rescue, registered before its data, not a rerun of this grid. #2837 is not merged.

**Reading.** The CPU is new work, not moved work: Wikidata at 10 threads spends 445.0 ms of CPU
appending and 484.8 ms with the helper (+40 ms for 51 k pages, about 0.8 us a page), where the
VM probe saw 0.984. The VM had 260 MiB of L3; the i9-10900K has 20 MiB, shared by ten decoders.
With 8 MiB pieces and 2 ahead the helper zeroes up to `(2 + 2) x 8` = 32 MiB in front of the
reader, so on the i9 the zeroed lines are evicted before the reader overwrites them: each
output line is written back as zeros, read again for ownership, and written back again, where
the append's fault zeroes a page and overwrites it while it is still cached. The pool
counters on the same machine (bench-pool-thread-counters, 8 December) show the 10-thread
decoders are already DRAM-stall dominated, so extra output traffic is paid in decoder cycles.
The random guard (output about the size of its input) adds CPU the same way and touches up to
32 MiB past the end of its output before `shrink_to_fit` returns it (+13.6 MiB VmHWM). At 4
threads the extra CPU, on 4 CPUs shared with the helper, is wall.

## Rescue r1 registration (frozen before any data, 8 December 2026)

**One rescue: a cache-resident lookahead.** `Shape::for_input` takes 1 MiB pieces (was 8 MiB),
still at most 2 ahead, so at most `(2 + 2) x 1` = 4 MiB is touched ahead of the reader, a fifth
of the i9's L3, and at most 4 MiB past the end of a small output. Nothing else changes: the
same `assemble`, the same one `unsafe` line, the same first epoch (`max(8 x input, 1 MiB)`).
The B5 argument is shape-independent (points 1-5 hold for every `piece >= 1`, `ahead >= 0`)
and `whole::b5` already sweeps pieces 0..17 bytes, ahead 0..3; the production-shape test adds
300 blocks of up to 5000 bytes so that the 1 MiB pieces are crossed many times. No new or
changed `unsafe`. The touched-ahead bound in the module doc is corrected to `(ahead + 2) x piece`
(B5 review note (a)).

Recipe `bench/cooperative/bench-whole-output-prefault-r1-i9.json`, schema 2, purpose
`comparative-development`, investigation `decode-parallel-prefault-output`: the registration
above, unchanged in arms (`mibz2-whole-append` reference, `mibz2-whole` with r1), threads (4
and 10, `--spread`), files and hashes, grid (2 batches x 8 rounds, 1 warmup, 60 s settle) and
budgets (`batch_seconds` 600, `budget_seconds` 1200). The investigation's 2400 s budget had
479 s spent; r1 spends at most 1200 s more. The candidate role is this branch's code commit,
which includes master 04e37daf's decoder (merged in), so both arms decode with current master's
decoder and differ only in assembly.

**Decision rule (the original rule, unchanged, applied to r1):** STOP if Wikidata at 10 threads
has paired median wall ratio above 0.98. PASS if Wikidata at 10 threads is at most 0.98 with
the 95% upper end below 1; Wikidata at 4 threads interval's lower end at most 1; CPU ratio
(geometric mean, as reported above) at most 1.02 on Wikidata at both thread counts; VmHWM
at most +48 MiB on every cell; guards' wall point estimate at most 1.05. **Otherwise the
rescue is spent:** no further rescue of this grid; record a dead-ends row scoped to whole-output
first-touch on the i9 at these shapes, with the measured CPU and 4-thread costs, and close the PR.
A PASS merges this PR under the gates (the B5 review of 200ea4b8 stands: r1 changes no unsafe
code; CI's Miri, fuzz-smoke and the full suite at the exact head).

### Pre-data pin amendment (13 December 2026)

No r1 data exists: no `ready/bench-whole-output-prefault-r1-i9` tag, receipt or evidence was
ever written. The r1 pin as registered could not be dispatched. The recipe allows dispatch only
at a pin whose `src`, `Cargo.*` and `examples/ab.rs` equal the candidate 6a996503. At every such
pin CI's `rust` job fails at `cargo fmt --all --check`: r1's test list in `whole::b5` grew past
100 columns. That job stops at the fmt step, so clippy and the test suite never ran there, and
`pre-commit` was red from the master it was based on. So the recipe was never "frozen, reviewed
and green".

The amendment changes only the candidate pin. The new candidate is 874aca16: 965262f2 (#2902's
head), with master 840f6722 merged in (a clean merge; `src/lib.rs` auto-merged) and
`cargo fmt` applied to that one test (`git diff -w` shows no change outside the reflowed
array). Both arms still come from one executable and differ only in assembly. They now decode
with master 840f6722's decoder instead of 04e37daf's, which is the same reason r1 merged master
in the first place. The arms, threads, files and hashes, grid, budgets and decision rule above
are unchanged. Local checks at 874aca16: `cargo clippy --all-targets --all-features -D warnings`
is clean and `cargo test --release --lib whole::` passes 4 of 4. This amendment needs an
independent exact-head review of the recipe before its ready signal is set.

## Results: bench-whole-output-prefault-r1-i9 at 0a276e1a (13 December 2026) — short of PASS, rescue spent

Attempt `bench-whole-output-prefault-r1-i9/20261213T193843Z-0a276e1a2ae1` on the i9: exit 0,
2/2 batches. Final bundle `...-batch-0001.tar.gz` (sha256 `9b3448b1fc43...`, evidence commit
03d4e49e) and batch 0's bundle (`602ece83baf0...`) match their receipts. The final bundle's
`batch-0000.json` is byte-identical to batch 0's. Candidate role 874aca16, head 0a276e1a. The
bundle's `plan.json` equals the registered recipe at 0a276e1a (key-sorted JSON identical).
`coop_measure.verify_grid` passes: 192 runs, effort 479.0 s, one output hash per file, the same
hashes as the 200ea4b8 run (`a8830caee5c511a6` Wikidata, `fc777964fd9417b8` text,
`bb2c86aa2b3fdab2` random). Scored with `score.py` (paired by batch and global round; ratio
`mibz2-whole / mibz2-whole-append`; `geo_ci` intervals; VmHWM as the difference of the arms'
medians, and the maximum of the candidate minus the minimum of the reference). On the 200ea4b8
bundle the same script reproduces the table above exactly.

| file | threads | wall ratio (median) | geo mean [95%] | wins | wall ms (append, whole) | CPU ratio geo [95%] | VmHWM delta MiB (median, max) |
|---|---|---|---|---|---|---|---|
| Wikidata x1 | 10 | **0.8177** | 0.8177 [0.8074, 0.8281] | 16/16 | 101.0, 82.4 | **1.0285** [1.0209, 1.0361] | -0.0, +1.4 |
| Wikidata x1 | 4 | 1.0106 | 1.0084 [0.9906, 1.0266] | 5/16 | 163.9, 165.6 | 1.0081 [0.9943, 1.0222] | +1.4, +12.7 |
| text | 10 | 1.0057 | 0.9983 [0.9832, 1.0136] | 7/16 | 17.3, 17.2 | 1.0274 [0.9982, 1.0574] | +2.5, +6.0 |
| text | 4 | 1.0058 | 1.0155 [0.9948, 1.0367] | 6/16 | 16.8, 17.2 | 1.0532 [1.0309, 1.0761] | +3.9, +6.8 |
| random | 10 | 1.0320 | 1.0239 [1.0112, 1.0367] | 2/16 | 19.1, 19.5 | 1.0245 [1.0027, 1.0468] | +3.0, +4.4 |
| random | 4 | 1.0165 | 1.0164 [1.0072, 1.0257] | 1/16 | 18.3, 18.5 | 1.0308 [1.0182, 1.0436] | +3.1, +4.3 |

**Verdict under the frozen rule: short of PASS, so the rescue is spent.**
- Not STOP: Wikidata at 10 threads is 0.818, with its interval wholly below 0.98.
- Passing conditions: Wikidata at 4 threads no longer loses (interval's lower end 0.991 <= 1). CPU at 4 threads is 1.008. VmHWM is at most +12.7 MiB against +48. The guards' wall is at most 1.024 against 1.05.
- The one failing condition: Wikidata CPU at 10 threads is 1.0285 [1.0209, 1.0361], above 1.02 (median process CPU 450.5 ms for append, 465.0 ms for whole).

As frozen: no further rescue of this grid, a dead-ends row scoped to whole-output first-touch on
the i9 at these shapes, and the PR (#3247) closes unmerged.

**Reading.** The cache-resident lookahead did what its registration predicted. It removed most of
the helper's extra work: CPU at 10 threads fell from 1.095 to 1.029, the 4-thread loss (1.064)
became neutral (1.008), and VmHWM fell from +10..+39 MiB to at most +12.7. The 10-thread gain
grew from 0.889 to 0.818 (about 18.6 ms of 101 ms). The comparison is like for like: both arms in
each run share one decoder, which is master 840f6722's here and 04e37daf's in the 200ea4b8 run, so
only the paired ratios carry across the two runs (review 6321632434). What remains is about
+14.5 ms of process CPU at 10 threads for 51 k first-touch pages, about 0.28 us a page: the
helper's page-touch loop plus a second thread taking the faults. The guards' CPU (text 4T
1.053) is the same fixed helper cost on a 17 ms output, though their wall stayed within bounds.
Any future attempt must be a distinct mechanism, not a re-shaping of this helper. One example
would charge the faults to the reader through `MAP_POPULATE` or `madvise(MADV_POPULATE_WRITE)`
on the reserved tail, which adds no second thread. Another would use a size threshold that
keeps the append below a few MiB of output. Each needs its own registration.
