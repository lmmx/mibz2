# Independent review of PR #3486 (`prefix-budget-placement`)

* **Target PR:** #3486 (`research/prefix-budget-placement`)
* **Reviewed exact head:** `efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96`
* **GitHub review:** `6360241562` (`Verdict: FIT TO QUEUE`, `Reviewer instance: 06b588c88447b11d`)
* **Investigation reviewed:** `decoder-composition--prefix-budget-placement`
* **Cooperative recipe:** `bench/cooperative/bench-prefix-budget-placement-i9.json`
* **Registration digest:** `1223eb540efcc5d8484fb2fac185546a8701d1a79872fe798ec785008f7508c6`
* **Scope:** One 2,400 s cooperative i9 `transfer-confirmation` screen (2 batches × 8 measured rounds + 1 warmup, `batch_seconds = 1200`). No production adoption clearance is implied; independent `SCREEN-PASS` verdicts on both Wikidata ×1 and Wikidata ×4 are required before a separate production-port PR.

## B5 safety audit

* `src/placed.rs` enforces `#![forbid(unsafe_code)]`; `linear.rs` and `budget.rs` contain zero `unsafe` blocks.
* The only `unsafe` code is `zero.rs::try_zeroed(n)` (23 lines, 2 `unsafe` calls):
  * `n == 0` returns `Some(Vec::new())` before `alloc_zeroed`, avoiding zero-sized layout UB.
  * `Layout::array::<u8>(n)` checks `n <= isize::MAX` with alignment 1, matching `Vec<u8>`.
  * A null return from `alloc_zeroed` immediately returns `None`; no operation between `alloc_zeroed` and `Vec::from_raw_parts(p, n, n)` can panic or leak.
  * All `n` bytes are zero-initialized (valid for `u8`), `len == cap == n`, global allocator matches `Vec<u8>`, so subsequent `truncate`, `shrink_to_fit`, `reserve`, and `Drop` are sound.

## Algorithmic, malformed-input, and contract audit

* `candidates` bounds candidate metadata at `MAX_BLOCKS = 16_384` every 64 KiB per stripe and on merge; `budget()` checks strict monotonicity (`start < end <= eof`), levels `1..=9`, saturating arithmetic, and capacity `<= min(24 * data.len(), 1 GiB, sum of block charges)`.
* `Pool::worker` and `Decode::epoch` wrap speculative work in `catch_unwind`, cancel and wake waiters on any error, panic, thread-spawn failure, or capacity shortfall (`st.need != 0`), and verify the exact bit-ordered stream chain (`valid()`) including headers, block boundaries, combined CRCs, and EOF before accepting. Any refusal discards the speculative buffer and falls back to `mibz2::decode_parallel`, preserving byte-exact output and error parity.
* `budget::guarded` dispatches via `crate::parallel::pool_workers_here(threads, Kernels::detect())` with no private override; `transfer.py` checks exact expected widths (`0` at 4T; `10/10/8/8/3` at 10T/20T) inside `call(&data)`.
* Both arms execute the same manifest-verified staged `ab` binary via `child.sh`, run the identical `compressed_input()` 4× doubling of `corpora/wikidata.bz2` before `marks().read`, time a single call over all 47,419,732 bytes through full 838,800,784-byte `Vec<u8>` return (`marks().api`), and hash every byte (`marks().verified`).
* `child.sh` writes only under `$root/target/` (compatible with native execution and rootless Podman housing) and executes `ab check-placement-x4` once in the discarded warmup prior to measured sampling.
* `physical.py` scores Wikidata ×1 and Wikidata ×4 separately against the same guard grid (`text`, `text-x8`, `random`), requiring `JOINT SCREEN-PASS` without cross-rescue, and reports paired ms, decimal GB/s, CPU, and median/max peak RSS.
* `roles.baseline` (`15b5aaa03f39918cf88b4a2cc1d1e7ae68d8ca7b`) matches current `origin/master` decoder sources (`src/`, `examples/ab.rs`, `Cargo.lock` unchanged aside from the 0.5.30 version bump).

## Independent verification executed

Run on a clean scratch checkout of `efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96` with `rustc 1.99.1`:

* `physical.py --carry efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96`: PASS (digest `1223eb540efcc5d8484fb2fac185546a8701d1a79872fe798ec785008f7508c6`).
* `validate.py`: PASS (both batch plans validated via `ab validate run` and `child.sh`; `test_physical.py` 7/7 OK).
* `transfer.py` + `cargo test --release --locked --lib --features pooled-division -- placed::contiguous`: 18/18 PASS.
* `pressure.py` (680 MiB `RLIMIT_AS`, `MALLOC_ARENA_MAX=2`, 3×80 MiB counterexamples × 4T/10T × shipped/placed/recover): 18/18 PASS, exact SHA-256 and `size == capacity == 83,886,080`.
* `zero_check.rs`: native 8,192+ round-trip allocation/growth/shrink/drop checks and 150 MiB `RLIMIT_AS` null-allocation recovery PASS.
* Direct `budget::projected` and `budget::probe` checks at 10T and 20T on repo guard corpora (`text.bz2` width 8, 7,937,675 B; `text-x8.bz2` width 8, 63,501,400 B; `random.bz2` width 3, 2,000,000 B) and staged `ab child` at 4T: exact output bytes and expected hashes (`fc777964fd9417b8`, `826eacf18008d332`, `bb2c86aa2b3fdab2`).
* Mechanical queue-gate verification: `validate_registration == []`, `validate_measure == []`, `queue_rows.green` PASS (`macos (macos-15, x86_64)` cancelled with `runner_id == 0`, `steps == []`, OPERATIONS exception `152698983505`), no prior queue row or receipt tombstone or `ready/`/`hold/` tag, `queue_row_review_error == None`, and `queue_row_independence_error == None` for review `6360241562`.

## Caveats

* Nightly Miri (`nightly-2026-12-15`) is not installed in this devbox; `check_zero.py` Miri and 4-mutant checks were audited by inspection alongside producer `data/safety.log` rather than re-executed under Miri.
* `corpora/wikidata.bz2` is absent in this devbox, so `ab check-placement-x4` was not executed locally; it runs automatically on the i9 inside `child.sh` before any measured sample.
* At readback, verify i9 identity/regime, final bundle completeness, manifest digests, and run `physical.py "$bundle" efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96` from a checkout of the exact pin.
