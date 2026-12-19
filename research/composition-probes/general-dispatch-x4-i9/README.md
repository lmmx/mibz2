# General dispatch on the i9: Wikidata x4 from one prepared file

Registration, frozen before data, 19 December 2026. Claim `cpu-identity-free-dispatch`
(#3714). Owner direction of 19 December 2026: settle `bench-general-dispatch-i9`'s 4- and
6-core gap (#3746) before merging.

## Why

`bench-general-dispatch-i9` (attempt `20261219T135934Z-00b78383de72`) found three
whole-output Wikidata x4 cells slower than master: 4 cores at 8 threads 1.0238 [1.0161,
1.0316], 6 at 6 1.0405 [1.0160, 1.0656], 6 at 12 1.0270 [1.0067, 1.0476]. At those
placements both builds take the same route (the stream decoder for whole outputs). The two
arms did not read the same input in the same way:

- `ab child` starts its timer (`t0`, `examples/ab.rs`, the in-process child) before
  `decode`, and `mibz2-whole`'s `whole()` reads its input inside that region.
- The pin's arms were given `wikidata-x4.concat`: `read_input` reads each of the four members
  and copies it into a `Vec` grown from empty, inside the timed region.
- Master's ab predates `.concat`, so `child.sh` gave it a materialised single file: one
  `fs::read` of a file whose size is known.

Whole x4 on the pin's older route carried +37 to +45 MB median RSS over master in every cell;
Wikidata x1 and the streaming family (which chains `File`s) did not.

## Question

With every arm reading the same single prepared x4 file, and nothing joined while timed, does
the candidate's shipped dispatch (`DIRECT_FROM_CORES` 8, `44366a1e`) lose anything to master
(`d9b58c32`) at 4, 6, 8 or 10 whole cores, in the default or the jcc32 build, and does its
8-core gain hold?

## Contract

| | |
|---|---|
| pin | a commit of #3714 where `git diff --quiet 44366a1ee860eef95c0ab7f6e1cdb1369f0501dc <pin> -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs` holds |
| arms | `child.sh`: `cand-default`, `cand-jcc32` (the pin's tree), `master-default`, `master-jcc32` (`d9b58c32`), each `mibz2-whole` (`decode_parallel`, the shipped dispatch; no `with_general_from`) |
| builds | all four the same way: `git archive` of the commit, `cargo build --release --locked --example ab`, RUSTFLAGS unset (default) or exactly `-C llvm-args=-x86-branches-within-32B-boundaries` (jcc32, as `bench/coop_kernel_bench.py`), cached by pin, base, commit, build and compiler, made at `validate` only |
| input | `wikidata-x4.concat`'s four members (each `corpora/wikidata.bz2`, 82f65ace…) joined once at `validate`, outside any run, into one cache file, size checked and its digest recorded; every arm reads that file |
| placement | each run on every CPU of the first N cores (`ab cores-list N`): 4 and 8 threads on 4 cores, 6 and 12 on 6, 16 on 8, 10 and 20 on all 10 |
| harness | `ab run`, fresh process a run, `--settle 2 --prespin-ms 100 --sysfs-state`, outputs hashed, arms back to back within each cell, their order rotated and reversed (`arm_order`) |
| batches | 2 batches × 8 rounds + 1 warmup each, ≤ 1200 s a batch, 2400 s in all (within the investigation's 7200 s, 4625 s already spent) |

## Decision rule (frozen)

A cell is (build, threads): `cand-B` over `master-B` on Wikidata x4. Its estimate is the
geometric mean of the paired rounds' wall ratios, with a 95% Student t interval on their
logarithms (`score.py`). A run's error, a pair's output hashes disagreeing, an unpaired round
or fewer than 12 pairs in a cell makes the attempt INVALID.

- **Regression:** a cell whose lower bound is above 1.00.
- **8-core gain:** at 16 threads on 8 cores the upper bound is below 1.00, in both builds.

**MERGE** when no cell of either build regresses and the 8-core gain holds. Otherwise
**HOLD**: #3714 does not merge until what differs is explained. Neither outcome restores the
CPU-name check.

## Budget

28 runs a round (4 arms × 7 placements), about 3 s each with the settle, about 85 s a round;
9 rounds a batch with its warmup, about 13 minutes, plus the four builds in the first batch.
About 30 minutes in all. Queue with `expect=40m`.
