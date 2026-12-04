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
