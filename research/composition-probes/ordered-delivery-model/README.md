# When faster workers shorten ordered delivery

**STOP for optimization decisions.** On disjoint inputs and worker counts the
event model predicted 31/42 directions (73.8%) with 21.2% mean absolute
relative wall-time error. It beat the baselines on point estimates of ratio
error, narrowly. The prespecified minimum was 75% direction and maximum
10% wall error. Keep the model as a diagnostic. No production change,
hardware request, adoption claim or change to #4233 follows.

The strongest counterexample to adding costs remains #4232. Removing
58.96% of dependent visits earned an optimistic 25.42 core-ms credit.
Dividing by six workers would suggest 4.24 ms off delivery. Rescheduling
all the blocks with that credit saves **0.104 ms in D, 0.340 ms in JCC32**
on the historical median shapes. Both are projections. No paid packet
decoder ran. The answer is sensitive to which blocks carry the work.

[Results, failures and next measurement](REPORT.md) ·
[Protocol](PLAN.md) · [Forecast freeze](FREEZE.md) ·
[42 predictions](forecast.json) · [Paired results](contrasts.tsv)

## Run the model

Use Python 3.12 and Git. The analysis uses only the standard library.
Start in the repository root. Keep the release tag, study branch history
and the separate historical evidence commit available. GitHub's archive
download lacks those objects.

```sh
git fetch origin tag v0.5.42
git fetch --no-tags origin 1812689a95111c8b0d23be76f0966479d05539f1
cd research/composition-probes/ordered-delivery-model
python3 verify.py
python3 replay.py D --packet --html /tmp/packet.html
python3 replay.py J --phase chase --remove 0.20
python3 replay.py D --scan 0.90 --packet --events
python3 replay.py c07 --recorded-workers 3 --slots 3 --html /tmp/window.html
python3 replay.py c03 --recorded-workers 5 --work 0.80 --cap-mib 6
```

Open a generated HTML file locally. Hover over a block to see issue,
worker start, publication, take and completion times. Highlight the last
dependency chain or zoom into a queue. Both schedules are simulated.
The JSON includes wall, last blocking index, time by critical role, peak
occupancies and integrals. Divide occupancy integrals by simulated span
(wall minus fixed) to obtain time averages. Positive gain means earlier
delivery. The phase and packet credits apply only to the historical
Wikidata ×1 scenarios. VM inputs replay a measured zero-dose trace as
a conditional scenario, independent of the frozen prediction calculation.
Changing worker counts here holds block demand fixed.

`verify.py` validates provenance and complete data, runs the model tests,
replays history, regenerates the forecast from training only, scores both
panels and checks the saved trace reports in a temporary directory.
No decoder or network calls are made by verification. It checks the
saved error-control log against its commit. To actually repeat that
differential test, build both libraries as below and run
`python3 errors.py` beside the scripts at the study tip.

## Dependency model

* In 0.5.42, `src/read.rs` starts a feeder. `src/parallel.rs` launches a
  serial compact-symbol scanner, FIFO jobs and block workers. The reader
  advances in order, then copies. A credit returns at **take**, before
  copying. A ready later block cannot satisfy an earlier request.
* [model.py](model.py) advances from completion to completion. A scanner
  needs input and a window credit. When unread ready bytes reach 12 MiB,
  scanner admission requires fewer than W+2 outstanding blocks and a
  worker needs an index below taken+W+2. Already running work may overshoot.
  Parked FIFO jobs occupy worker capacity. The model groups them at the
  FIFO front since all later indices fail the same gate. It omits mutex
  races, skips and wake order. It schedules FIFO onto the next available
  worker, recalculating releases after every change.
* At each event, k active tasks with C effective CPUs make progress at
  min(1,C/k) per task. This is a fair-share approximation. Excess elapsed
  service is runnable delay. The idle and byte-parked worker integrals are
  separate. Following the event that enabled each start back from the
  last copy partitions the span into CPU demand and sharing delay. An
  individual critical interval is not a guaranteed removable saving.
  Counterfactuals rerun the schedule. The final blocking index can move.
* For these VM files both chunks fit the two-entry channel. Readiness
  uses the chunk containing the block end, approximating adaptive
  lookahead. The measured feeder, scanner, worker and consumer demands
  come from the same call. The constructor and last-read to drop are held
  fixed. Input read-ahead can overlap creation slightly. Terminal scan,
  waking, allocation, joins, CPU throttling and shared-cache pressure are
  not independently predicted. Do not extrapolate to disk I/O, slow
  input, other kernels, arbitrary expansion ratios or whole output.
* [events.py](events.py) checks thread clocks, contiguous indices, causal
  marks, sizes, available credits and the locked ready-byte ledger. The
  read-wait partition sums to observed demand waits. `hol` integrates
  time while the reader wants an absent block and a later one is ready.
  `job_mean` includes enqueue and dispatch until JobGot. `starved_residual`
  subtracts CPU and scheduler delay from time in receive, including
  teardown and lock sleep. It is an idle proxy. No blocked interval
  is counted as CPU. Service uses SlotGot to next SlotWait, JobGot to
  locked Ready, and Taken to next ReadWait, on thread CPU clocks.
  `*_runq` is Linux schedstat runnable wait. Consecutive clocks can
  disagree over short intervals. The ledgers are in ms, byte-ms and
  block-ms, with byte and block means and peaks. Raw event rows contain
  thread, event, place, monotonic ns, CPU ns, schedstat wait ns, length,
  capacity. Unsized or unindexed fields use u64::MAX.
* [history.py](history.py) prices the archive under its own delivery
  contract. [predict.py](predict.py) transfers measured VM triples using
  the frozen shape rules. [score.py](score.py) keeps actual medians,
  paired ratios, uncertainty and signed errors for every cell.

## Repeat collection on a comparable Linux VM

Use an isolated checkout. The timed calls use a prefaulted contiguous
destination with 4 MiB Read slices and a Cursor source. Each input has
two compressed chunks and one read per block. Process launch, loading the
input and reference, prefaulting and byte comparison are outside timing.
Creation through drop is inside. The explicit release
`BzReader::parallel_workers(..., true)` fixes the OpenCells route even at
one worker. W always means actual workers here. This differs from
automatic requested-thread dispatch and the archive's file/hash contract.

Reproduce the held-out panel at the pre-outcome commit, where the
exclusive-create data path is still empty. The original training traces
and predictions are present there. Repetitions are no longer prospective.
For a fresh training panel instead use b1d018d8a and run
`python3 collect.py train` in place of the testing and scoring commands.
Use Rust 1.99.1, Cargo dependencies from the release lockfile and lbzip2
on PATH. No privileged counters are needed. Use a non-i9 VM.

```sh
# From repository root, after fetching the tag and study commits
git fetch --no-tags origin 21f17ee6f953542e4b5af5fb3642739f47c90245
git worktree add --detach ../model-replica 0b65dd1044927168185a9fb078b645e277fd29ff
cd ../model-replica
export RUSTUP_TOOLCHAIN=1.99.1
cargo build --locked --release --example windows
cd research/composition-probes/ordered-delivery-model
python3 build.py stock
python3 build.py experiment
python3 fixtures.py
python3 collect.py test
python3 score.py test
```

`build.py` exports the exact tag twice under ignored `work/`. Only the
second export gets clock marks, locked publication timestamps, feeder
events and spin doses. Both receive the same driver. Level zero turns
off event recording in primary experiments, with the trace feature still
compiled. Separate controls use the pristine library with default
features. The unmodified windows utility checks the extracted streams,
including both external decoders. Shape extraction uses scan bit positions
and libbzip2 on each original block with a single-block trailer. All
control and intervention outputs must match the reference byte for byte.
The first row of each gzipped data file records platform, source, UTC
start and binary hashes. Timings and binary hashes may vary on rebuilding.
