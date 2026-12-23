# Direct contiguous route: outputs past the 1 GiB first reservation

Owner direction, 17 December 2026 (claim `contiguous-large-output`). From 0.5.31 the direct
route (`placed::contiguous::budget::attempt_budget`) clamped its estimate to `MAX_OUTPUT`
(1 GiB), so `capacity > limit` never refused: an output past 1 GiB filled the reservation,
was refused at the first block that did not fit, and `decode_parallel` decoded the whole
input again on the stream route.

## Change

- `budget()` returns the unclamped estimate (still at most 24x the input).
- `attempt_budget` reserves the whole estimate first, lazily zeroed (`demand_zero::try_zeroed`,
  `alloc_zeroed`): untouched pages cost neither time nor resident memory. Only where that
  allocation fails does it reserve the estimate clamped to `MAX_OUTPUT`, exactly the former
  reservation.
- Wherever the next block does not fit (a clamped reservation, or a run-heavy block expanding
  past its share of the estimate), the joined epoch carries every plan and buffer; the
  destination grows by `try_reserve_exact` (safe code, no new `unsafe`) to at least that
  block's end and the next epoch continues. No block is decoded twice; no prefix is discarded.
- A growth reservation that fails is retried at halving sizes down to the end of the waiting
  block (`grow_toward`, 19 December 2026): the fallback is reached when the whole estimate could
  not be reserved, where growing straight back to the estimate tends to fail too. On the VM under
  `ulimit -v 2100000` (x8, 4 threads, the forced fallback) the attempt now completes byte for byte
  at 1.79 GB peak RSS, where it refused whole before and production then aborted on its own
  32x-input reservation.
- `attempt_within(.., reserve, limit)` exposes an injected first reservation and a hard
  limit for tests: a limit refuses only an output that does not fit, wherever the estimate
  lies (the estimate is an upper bound only for ordinary blocks).

Every input accepted before is still accepted: its output fit `min(estimate, 1 GiB)`, and the
new first reservation is the estimate, or that same clamped reservation when the estimate
cannot be reserved.

## VM measurement (exploratory, 4 vCPU, not production evidence)

`examples/large_output.rs`, Wikidata (`bench/wikidata.json`, sha256 `82f65ace...`) repeated,
4 threads, 5 rounds, arms rotated per round, every output checked against the first:

| input | output bytes | refuse (before) | grow (fallback) | estimate (now) | stream |
|---|---:|---:|---:|---:|---:|
| x4 | 838,800,784 | 442.6 ms | 432.7 ms | 438.1 ms | 526.6 ms |
| x8 | 1,677,601,568 | 1597.4 ms (fell back) | 1066.8 ms | 786.0 ms | 1058.5 ms |

Medians. At x8 the attempt now takes 0.49 of the former route's time and beats the stream
route; at x4 (under 1 GiB) the three direct arms are the same code path. The growth fallback
pays a single-threaded zero fill of the extension, which is why it is the fallback, not the
route. Raw rows: `vm/`.

## i9 registration (frozen before data, 17 December 2026)

The owner direction asks for a benchmark of an output above 1 GiB. The VM figures above are
indicative only (RULES C5); this is the i9 run.

| | |
|---|---|
| arms | `child.sh`: `fixed-whole` (the pin's `ab`, `mibz2-whole`: `decode_parallel` through the fixed direct route) and `master-whole` (the frozen v0.5.35 release `de62367f`'s own `ab`, `mibz2-whole`, built once into a cache by `child.sh`) |
| files | `wikidata-x8.concat` (eight copies of `corpora/wikidata.bz2`: 1,677,601,568 bytes out, past 1 GiB) and `wikidata-x4.concat` (four: 838,800,784 bytes, the control below 1 GiB), each materialised once into the cache for both arms; `corpora/wikidata.bz2` (82f65ace…, their member) is a corpus of the grid too, measured and reported, not judged; and the guards `a6b-aos6fp-ship-i9/corpora/{text,pattern,runs}.bz2` |
| threads | 10 and 20, `--unpinned` (every CPU of the i9: the direct route's admitted cell on both builds) |
| harness | `ab run`, fresh process a run, `--settle 2 --prespin-ms 100 --sysfs-state`, outputs hashed |
| batches | 1 batch of 12 rounds after 1 warmup, ≤ 1500 s |
| pin | `git diff --quiet 1deda13c4263e117ef587a4090affa38f6d72023 <pin> -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs research/composition-probes/contiguous-large-output/child.sh research/composition-probes/contiguous-large-output/score.py research/composition-probes/contiguous-large-output/wikidata-x4.concat research/composition-probes/contiguous-large-output/wikidata-x8.concat` |

**Amended 19 December 2026, before any data.** The candidate moved from `b8e37952` to
`4b2d4cbc`, which adds only the growth retry (`grow_toward`, `src/placed/contiguous/budget.rs`;
the route that reserves the whole estimate, the one this run measures on the i9, is unchanged).
Arms, files, threads, harness, batches, budget and the rule below are unchanged; no run of this
recipe has been queued or read.

**Reconciled 23 December 2026 onto v0.5.35, before any data.** `origin/master` moved past
0.5.34 and 0.5.35 without changing `src/placed/` or `src/demand_zero.rs` (`src/lib.rs` still
calls `attempt_budget` with `MAX_OUTPUT`). Baseline moved from 0.5.33 (`c85b6d2c`) to v0.5.35
(`de62367f42d7912b58bc93cbffe32e556aa2a11a`), and candidate moved from `4b2d4cbc` to
`060d776fe837012a2d0b43f937265906c2bd47a9` (v0.5.35 plus the unchanged three-file
`src/placed/contiguous/` diff and updated `child.sh`), so both arms isolate
`contiguous-large-output` without confounding 0.5.34/0.5.35 changes (`#3801`, `#3858`, `#3873`).
Arms, files, threads, harness, batches, budget and the rule below are unchanged; no run of this
recipe has been queued or read. The readback reports `api_s` and `rss_kb` per arm alongside the
frozen wall verdict.

**Amended 23 December 2026, before any data (second amendment of the day): outputs below 1 GiB.**
The v0.5.35 route also refuses, and decodes again on the stream route, any input whose output
passes its estimate, whatever its size: `pattern` and `runs` (the first block passes 24 times
the input), and CI's `text` (15,875,364 bytes out against 15 blocks' 15,728,640: refused at the
last block). This change alters that route too, and neither x8 nor x4 measures it. Its growth
also zero-filled on one thread over 8 to 18 epochs on repetitive inputs (`pattern` repeated 8
times took 1.17 of v0.5.35's time on a VM; review 6479151016 found the same independently).
- **Candidate:** `060d776f` moves to `1deda13c4263e117ef587a4090affa38f6d72023`. Where the output is expected to pass twice the
  destination, that is reserved afresh, lazily zeroed, at the output projected from the planned
  blocks, and the short written prefix is copied into it; growth in place stops at the
  projection (`State::projected`, `reserve_past`, `src/placed/contiguous/budget.rs`). The route
  that reserves the whole estimate, x8's and x4's, is unchanged.
- **Guards:** the tracked `text`, `pattern` and `runs` corpora of `a6b-aos6fp-ship-i9` join the
  grid at 10 and 20 threads and are judged (rule below). Arms, threads, harness, batches and
  budget are unchanged, as are the x8 and x4 rules. No run of this recipe has been queued or read.
- **VM figures** (4 vCPU, 4 threads, the attempt forced; exploratory): `vm/estimate-overshoot-t4.txt`.

**Rule (frozen, `score.py`).** fixed over master at each (corpus, threads): the geometric
mean of the paired rounds' wall ratios with a 95% t interval on the logarithms. PASS when
all hold:
- on Wikidata x8, the upper bound is below 1.00 at both 10 and 20 threads (the second decode
  is gone);
- on Wikidata x4, no lower bound is above 1.02 (no confirmed loss below 1 GiB);
- on the guards, no loss beyond noise (lower bound above 1.00) has a point estimate above 1.015
  on `text` or 1.05 on `pattern` and `runs` (PERFORMANCE-POLICY §2, rules 2 and 3).

Any run's error, or any pair's hashes disagreeing, is INVALID. A FAIL is reported with its
estimates and blocks the merge until it is understood.
