# decode-parallel-prefault-output: the whole-output first-touch helper in `decode_parallel`, on the i9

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
