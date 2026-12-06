# decoder-composition--a6b-aos6fp-ship-i9

**Question (frozen 4 December 2026, before any physical data).** On the physical i9-10900K, under
shipped scheduling, does #2484's minimal shipped-contract drop-in `OptOpenCells<AOS6FP_U128>`
(Aos6Hot node layout plus a 1 KiB `u128` per-character dictionary, `PerChFull`, in the Open
route's A6b endpoint) beat shipped `OpenCells` in elapsed wall on Wikidata, without harming text
or peak RSS? And how much of any difference belongs to the endpoint itself, rather than to the
probe's reimplementation of the shipped adapter or to running in a separate executable?

**Why this question, and why it is distinct.** The U9/U10 stacks of #2499 (screened on the i9
by other investigations today) compose this same `PerChFull` u128 dictionary with a clamped
stride-256 chase, direct `PackedWord32` emission, header routing and their own pool. A stack-level
result cannot say which piece transferred. #2484 measured the endpoint alone inside unmodified
`BzReader::parallel_workers_with`: -5.54% Ir, -7.85% L3 read misses, -7.37% L3 write misses
(Callgrind), and 0.9687x [0.9216, 0.9907] JCC-32B 1W CPU on a 2-vCPU VM. That VM interval is
diagnostic only. This is the smallest production-shaped piece of today's Open-route compositions,
so its physical transfer is the most directly portable reading. It is also an independent check
on the cooperative `ARM@EXE` route that the sibling screens use: a cross-executable A/A against
`ab`'s own `mibz2`.

## Arms (all at the same thread count in every cell: equal total-thread budgets)

| arm | executable | decoder |
|---|---|---|
| `mibz2` | `ab` (built at the pin by `measure.prepare`) | production's default decoder |
| `ship-open` | `child.sh` | `parallel_lazy_as::<Counted<OpenCells>>` |
| `ship-open-aa` | `child.sh` | identical code to `ship-open` under another name (in-executable A/A) |
| `opt-narrow` | `child.sh` | `parallel_lazy_as::<Counted<OptOpenCells<SHIP_ORIG_NARROW>>>`: #2484's matched reimplementation of shipped `PackedNarrow` |
| `opt-aos6fp` | `child.sh` | `parallel_lazy_as::<Counted<OptOpenCells<SHIP_AOS6FP_U128>>>`: the candidate |

At 1 thread every `child.sh` arm is one lazy worker of its kernel
(`parallel_workers_with::<K>(r, 1, SLOTS_PER_THREAD)`), as #2484 measured it. That is a kernel
diagnostic, not shipped 1-thread dispatch; `mibz2` at 1 thread is `BzReader::new`, a different
shape, and is reported only. At 4, 10 and 20 threads `parallel_lazy_as` is production's plan,
trim and window with only the lazy kernel replaced. On the i9 these cells are lazy (4: lazy
`Workers(4)`, 16 slots; 10 and 20: 8 trimmed lazy workers; research/explorations/coop-policy-paired).

`Counted<K>` forwards every `InverseBwt` call and counts them. A child whose kernel never ran
(production built an eager decoder) records the error "kernel under test never ran". The
cooperative `verify_grid` refuses any run with an error, so a complete grid proves every probe run
used the kernel under test. (This fired locally: on a 4-CPU container, `parallel_lazy_as` at 2 or 4
threads builds the eager decoder.)

## Exact contract

- Output: every run's `ab` output hash (examples/ab.rs `Hash`, copied verbatim into the child) is
  the same across the whole grid: Wikidata `a8830caee5c511a6` (209,700,196 bytes, the hash of the
  earlier i9 policy runs), text `fc777964fd9417b8` (7,937,675 bytes). `verify_grid` enforces one hash.
- Local exactness (`child.sh check`, against `mibz2::decode`): all four child arms at 1 and 10
  threads on Wikidata, text, `runs` and `pattern` (ab gen scale 1): 32/32 PASS with the kernel
  invoked (431, 8, 1 and 6 calls). The 4-thread cells there are the container's eager decoder.
- Malformed input: the child decodes through `BzReader`, so errors are the shipped reader's;
  #2484 checked 13/13 malformed `ErrorKind` parity for the adapter. Not re-measured here.
- Memory: `rss_kb` is `getrusage(RUSAGE_SELF).ru_maxrss` in every arm (nix, no FFI of ours),
  `ab child`'s definition. Compressed input is streamed from the file, as in `ab`.
- Safety: `#![forbid(unsafe_code)]` in the child. No production source changes.

## Registration

`bench/cooperative/bench-a6b-aos6fp-ship-i9.json` (Wikidata) and
`bench/cooperative/bench-a6b-aos6fp-ship-i9-text.json` (text guard), schema 2,
`comparative-development`, investigation `decoder-composition--a6b-aos6fp-ship-i9`:

- Wikidata: 2 batches of 10 global rounds (each batch balanced: 10 = 2 x 5 arms), 1 warmup,
  `batch_seconds` 600, `budget_seconds` 1200. Text: 1 batch of 10 rounds, `budget_seconds` 600.
- threads 1, 4, 10, 20; unpinned, prespin 100 ms, `--sysfs-state`, settle 60 s before each batch;
  the regime keys of the policy runs.
- `investigation_budget_seconds` 3600 across this investigation's experiments (room for one
  evidence-informed variant).
- `roles.candidate` = `948f39835d8b012445a9f9bf18f9cb52df514702` (decoder source). Dispatch only at a
  pin where `git diff --quiet 948f3983 <pin> -- src Cargo.toml Cargo.lock
  research/composition-probes/a6b-selective-intern-and-overlay-compose` holds.
- `child.sh` builds the child at the dispatched commit (`cargo build --release --locked`, root's
  fat-LTO release profile, the pinned toolchain), stamped with commit and `rustc --version`, inside
  the first discarded warmup run; it never reuses a binary built at another commit.

## Frozen decision rule

Scoring runs only after `verify_grid` accepts the complete grid. Per (corpus, threads), paired by
global round: the ratio of walls `X / ship-open`, summarised by `bench/coop_decoder.py`'s `geo_ci`
(geometric mean, 95% t-interval). Below 1 means X is faster.

1. **Validity (per Wikidata cell).** The A/A ratio `ship-open-aa / ship-open` has an interval
   containing 1 and a point within 1.5% of 1. A cell failing this is INVALID and not judged.
   If fewer than two of the three shipped-shaped cells (4, 10, 20) are valid: VOID.
2. **REGRESSES** if any valid Wikidata cell, or any text cell, has `opt-aos6fp / ship-open` with
   interval low end above 1.
3. **TRANSFERS** if not REGRESSES and `opt-aos6fp / ship-open` has interval high end below 1 in at
   least two of the valid cells at 4, 10 and 20; and its median `rss_kb` ratio to `ship-open` is at
   most 1.05 at 10 and 20 threads on Wikidata; and no text cell's point exceeds 1.03.
4. Otherwise **INCONCLUSIVE**. The 1-thread cell is the kernel diagnostic: reported, not deciding.
5. **Attribution, reported in every case:** `opt-narrow / ship-open` (the reimplementation's own
   cost) and `opt-aos6fp / opt-narrow` (the endpoint's matched effect). If the endpoint's matched
   effect is a win but the reimplementation's cost cancels it, the reading is that the endpoint
   should be tried as a change to shipped `OpenCells` itself, not through the adapter.
6. **Cross-executable reference, reported:** `mibz2 / ship-open` at 4, 10 and 20. A point beyond
   3% from 1 is flagged as a process-shape difference between `ab`'s child and an `ARM@EXE` child
   (ab's child runs a thread sampler; this one does not), relevant to every `ARM@EXE` screen.

Diagnostic only: no production change, adoption or default follows from any outcome. A TRANSFERS
reading names its next step as a root `OpenCells` endpoint port under the ordinary claim, B5 if
unsafe is touched, and C6 physical adoption against its merge base.

**Evidence-informed variant (pre-registered option, within the 3600 s ceiling).** After the
readback, one variant chosen from the cell with the largest consistent `opt-aos6fp / opt-narrow`
gap: either more rounds at that thread count, or the sibling endpoints `AOS6FP_LPAIR` /
`AOS6FP_ALLPAIR` at it. Frozen in this file before its data.

## Record (append-only)

- 2026-12-04: registered and frozen. Not yet run.
- 2026-12-04: ready tags set at `7de3aeb71af3db4ecbb5f66d3b34f892c614ba99` (#2504; dispatch condition
  held). Both plans were taken within a minute.
- 2026-12-04: **run and read back.** Wikidata attempt `bench-a6b-aos6fp-ship-i9/20261204T200023Z-7de3aeb71af3`:
  2 batches (20:00:30-20:02:41Z, then to 20:04:40Z), final evidence `edf9d0ed`, bundle sha256
  `b8b3e474...5eff36` (checked). Text attempt `bench-a6b-aos6fp-ship-i9-text/20261204T200508Z-7de3aeb71af3`:
  final evidence `45849d70`, bundle sha256 `8a209088...7d284b` (checked). Both bundles pass
  `cooperative.verify_bundle` and `verify_grid`: 400 runs, one hash `a8830caee5c511a6`, effort 218.6 s;
  and 200 runs, one hash `fc777964fd9417b8`. Every child run therefore invoked its kernel.
  Scored by `score.py` (walls over `ship-open`, paired by global round, `geo_ci`; below 1 is faster):

  | Wikidata T | A/A | narrow/ship | **aos6fp/ship** | aos6fp/narrow | mibz2/ship | median wall ship, aos6fp (ms) | RSS aos6fp/ship |
  |---|---|---|---|---|---|---|---|
  | 1 | 0.995 [0.986, 1.004] | 0.980 [0.970, 0.990] | **0.958 [0.948, 0.969]** 19/20 | 0.978 [0.969, 0.987] 17/20 | 1.166 (other shape) | 285.5, 274.2 | 1.013 |
  | 4 | 0.979 [0.952, 1.007] invalid | 0.962 [0.934, 0.991] | 0.957 [0.914, 1.001] 18/20 | 0.995 [0.958, 1.032] | 0.990 [0.965, 1.017] | 81.9, 78.1 | 1.012 |
  | 10 | 1.013 [0.980, 1.047] | 0.999 [0.980, 1.020] | 0.981 [0.955, 1.008] 14/20 | 0.982 [0.954, 1.010] 15/20 | 1.029 [1.003, 1.057] | 48.2, 47.0 | 1.005 |
  | 20 | 1.002 [0.970, 1.035] | 0.998 [0.974, 1.023] | 0.982 [0.959, 1.006] 14/20 | 0.984 [0.952, 1.016] | 1.021 [0.991, 1.051] | 48.0, 47.4 | 1.014 |

  Text guard (10 rounds): `aos6fp/ship` 0.996, 1.010, 0.987, 1.004 at 1/4/10/20, every interval's
  low end below 1; RSS ratio 0.999-1.002. (The text A/A at 10 threads, 0.976 [0.957, 0.994], excludes
  1 on 16.8 ms decodes; the frozen A/A rule binds Wikidata cells only, and it is reported.)

  **Frozen verdict: INCONCLUSIVE.** A/A-valid shipped-shaped cells are 10 and 20 (4 fails the 1.5%
  A/A bound at 0.979). No cell regresses and the text guard and RSS pass. But the candidate's interval
  stays below 1 in neither valid cell (-1.9% and -1.8%, 14/20 rounds each).
  **Reading.** As a kernel the endpoint transfers clearly: one lazy worker is 4.2% faster than shipped
  `OpenCells` on the i9 (the VM had 0.9687 [0.9216, 0.9907] JCC-32B), and RSS stays within 1.4%.
  About half of that is #2484's reimplementation of the adapter: `opt-narrow` is already 2.0% faster
  than shipped at 1 worker. The endpoint's matched effect is the other 2.2% (`aos6fp/narrow` 0.978).
  Under shipped scheduling at 10 and 20 threads, the 8 trimmed workers decode Wikidata x1 in about
  48 ms. There the point effect is -1.8 to -1.9%, within 20 rounds' noise. The cross-executable reference
  is close to process-shape parity at 4 and 20 threads (0.990, 1.021). At 10 threads `ab`'s own
  child is 2.9% slower than this child [1.003, 1.057], just under the 3% flag.
  That is a caution for any `ARM@EXE` screen that compares a probe child with `ab`'s native arm:
  compare probe arms with each other, inside one child.
- 2026-12-04: **evidence-informed variant, frozen before its data**:
  `bench/cooperative/bench-a6b-aos6fp-ship-i9-v1.json`. By the pre-registered rule, the largest consistent
  matched gap (`aos6fp/narrow`) is at 1 thread (0.978, 17/20). There more rounds add nothing, so the
  rule's other option applies: #2484's sibling endpoints `AOS6FP_LPAIR` and `AOS6FP_ALLPAIR`
  (`Aos6FastPerCh(1)`, `(2)`) join at 1 thread. The verdict was decided by the unresolved shipped-shaped
  cell. Its largest matched gap is at 10 threads (0.982, 15/20), so 10 threads runs in the same plan for more rounds.
  Arms: `mibz2` plus the six child arms; threads 1 and 10; Wikidata; 4 batches of 14 balanced
  global rounds (56 rounds); `budget_seconds` 900 (investigation spent about 330 s of 3600). Same
  child, dispatch condition, arguments and regime.
  **Variant rule.**
  - 10 threads: the original A/A validity bound applies. If valid, `opt-aos6fp/ship-open` with
    interval high end below 1 reads **SHIPPED-SHAPE GAIN CONFIRMED at 10 threads**. Low end above
    1 reads REGRESSES. Otherwise the reading is **NO SHIPPED-SHAPE GAIN RESOLVED**, with its
    interval reported as the bound.
  - 1 thread: the endpoints are ranked by `X/opt-narrow`. An endpoint beats `opt-aos6fp` only if
    `X/opt-aos6fp` has interval high end below 1.
  - Diagnostic only. The original INCONCLUSIVE verdict stays frozen; the variant gives its own reading.
- 2026-12-04: v1 ready at `e77fb2fdce554ea14c62718e7154f195135557be` (#2508; dispatch condition held).
- 2026-12-04: **v1 run and read back.** Attempt `bench-a6b-aos6fp-ship-i9-v1/20261204T203251Z-e77fb2fdce55`,
  4 batches, final evidence `bf4a22af`, bundle sha256 `40c45a12...d0e960` (checked); `verify_bundle` and
  `verify_grid` pass: 784 runs, one hash `a8830caee5c511a6`, effort 432.2 s (`data/readback-v1-e77fb2fd.txt`).

  | T | A/A | narrow/ship | aos6fp/ship | lpair/ship | allpair/ship | aos6fp/narrow | mibz2/ship |
  |---|---|---|---|---|---|---|---|
  | 1 | 0.992 [0.986, 0.997] | 0.987 [0.982, 0.992] | 0.959 [0.953, 0.964] 54/56 | 0.958 [0.953, 0.964] 56/56 | 0.964 [0.959, 0.969] | 0.972 [0.966, 0.977] | 1.175 (other shape) |
  | 10 | 1.000 [0.983, 1.017] | 0.994 [0.978, 1.011] | 0.984 [0.968, 1.0006] 36/56 | 0.977 [0.960, 0.994] 41/56 | 0.988 [0.969, 1.007] | 0.990 [0.974, 1.006] | 1.020 [1.004, 1.036] |

  **Frozen v1 readings.** 10 threads: A/A valid; **NO SHIPPED-SHAPE GAIN RESOLVED**, bound
  0.984 [0.968, 1.0006]. 1 thread: neither sibling endpoint beats AOS6FP (LPAIR 0.9996 [0.994, 1.006];
  ALLPAIR 1.0056 [1.0005, 1.0107], slightly worse).
  **Reading.** The kernel gain replicates across attempts and pins: 0.958 then 0.959 at one lazy
  worker. With 56 rounds the matched endpoint effect is -2.8% and the reimplementation's -1.3%. At
  1 thread the in-executable A/A is 0.992 and excludes 1: a residual order or position effect of
  about 0.8%. That is small beside the 4.1% effect, but it is a limit on reading any sub-1% kernel
  difference from these child arms. Under shipped scheduling at 10 threads, the original endpoint's
  gain is no larger than 3.2% and is not resolved. The cross-executable gap replicates
  (`ab`'s native child 2.0% [0.4, 3.6] slower than the `ARM@EXE` child at 10 threads, after 2.9% in the
  first attempt): two independent attempts now show it. Screens that compare a probe child with
  `ab`'s native `mibz2` carry about a 2-3% process-shape bias at 10 threads in the native arm's
  disfavour, so compare probe arms inside one child. Post hoc, among several comparisons, LPAIR at
  10 threads reads 0.977 [0.960, 0.994]. That is a hypothesis, not a finding.
- 2026-12-04: **v2, frozen before its data: a pre-registered confirmation of the LPAIR hypothesis.**
  `bench/cooperative/bench-a6b-aos6fp-ship-i9-v2.json`: `ship-open`, `ship-open-aa`, `opt-aos6fp`,
  `opt-aos6fp-lpair` (one child; no cross-executable arm), threads 10 and 20, Wikidata, 6 batches of 16
  balanced global rounds (96), `budget_seconds` 900. The investigation has spent about 700 s of 3600.
  **v2 rule.** The A/A validity bound applies per cell (interval contains 1, point within 1.5%).
  - **LPAIR SHIPPED-SHAPE GAIN CONFIRMED** if `opt-aos6fp-lpair/ship-open` has interval high end
    below 1 in both valid cells.
  - **REGRESSES** if either valid cell's interval low end is above 1.
  - Otherwise **NOT CONFIRMED**, with both intervals reported as bounds.
  - `opt-aos6fp/ship-open` and `lpair/aos6fp` are reported, not deciding.
  - Diagnostic only. A confirmation names its next step as a root `OpenCells` endpoint port under
    the ordinary claim, followed by C6 physical adoption; nothing is adopted here.
- 2026-12-05: v2 ready at `0cd477b7e2513d35eca180f0a653344b9a02de86` (#2511; dispatch condition held).
- 2026-12-05: **v2 run and read back.** Attempt `bench-a6b-aos6fp-ship-i9-v2/20261205T074116Z-0cd477b7e251`,
  6 batches interleaved with other investigations' attempts. Final evidence `911ef7d2`, bundle sha256
  `e9ae8d2f...39ac9ea` (checked). `verify_bundle` and `verify_grid` pass: 768 runs, one hash
  `a8830caee5c511a6` (`data/readback-v2-0cd477b7.txt`).

  | T | A/A | **lpair/ship** | aos6fp/ship (reported) | lpair/aos6fp | RSS lpair/ship |
  |---|---|---|---|---|---|
  | 10 | 1.006 [0.994, 1.018] | **0.982 [0.970, 0.994]** 68/96 | 0.978 [0.968, 0.989] 70/96 | 1.004 [0.991, 1.017] | 1.009 |
  | 20 | 1.007 [0.994, 1.019] | **0.981 [0.970, 0.993]** 68/96 | 0.978 [0.967, 0.988] 70/96 | 1.004 [0.992, 1.016] | 1.007 |

  **Frozen v2 reading: LPAIR SHIPPED-SHAPE GAIN CONFIRMED** in both A/A-valid cells.
- 2026-12-05: **disposition.** The investigation spent 1137.9 s of its 3600 s ceiling across
  4 experiments and 2 + 1 + 4 + 6 = 13 batches.
  - **The physical answer to the question.** #2484's `Aos6FastPerCh` u128 per-character
    dictionary in the Open route's A6b endpoint transfers to the i9. As a kernel it is 4.1-4.2%
    faster than shipped `OpenCells` at one lazy worker (0.958, 0.959 in two attempts). Under
    shipped scheduling at 10 and 20 threads, the 8 trimmed workers on Wikidata x1, it is about 2%
    faster with no RSS or text cost. The pre-registered LPAIR form is confirmed at 0.981-0.982. The
    original AOS6FP form reads 0.978 over the same 96 rounds, but that is reported rather than
    deciding, because v1 left it unresolved at 0.984 [0.968, 1.0006]. LPAIR and AOS6FP do not
    differ (1.004 [0.991, 1.017]); ALLPAIR is no better at one worker.
  - **Attribution.** At one worker, about a third of the probe's kernel gain is #2484's
    reimplementation of the adapter (`opt-narrow`, -1.3% to -2.0%); the rest is the endpoint (-2.2%
    to -2.8% matched). A port should therefore change shipped `OpenCells`' own endpoint, and it
    should check whether the reimplementation's own saving is separable.
  - **Method finding for every `ARM@EXE` screen.** `ab`'s native child ran 2.0-2.9% slower than a
    probe child at 10 threads, in two attempts. Compare probe arms inside one child. The child
    arms' in-executable A/A stayed within 0.8% throughout.
  - **Next eligible action (outside this investigation, which makes no production edit):** port the
    `Aos6FastPerCh(0 or 1)` u128 dictionary into root `src/open` (shipped `OpenCells`' endpoint)
    under its ordinary claim, with B5 if unsafe is touched, then a C6 physical adoption run against
    its merge base at the operating points above. This record is the evidence for that port's
    expected effect (about -2% at 10/20 threads, about -4% at one worker) and its frozen arms.
