# Changelog

The benchmark (`bench/`, `examples/ab.rs`, `examples/phases.rs`, `.github/workflows/bench.yml`):
how mibz2 is measured, not what is measured. Changes to the decoder are what the
benchmark measures, and never change its version.

Its version is `BENCH` in `bench/report.py`, and every result records the version that
measured it.

**What each kind of change is:**
- **Major:** a change to what is measured or how, which changes a figure's meaning. That
  covers the corpora and their scale, the rounds, the thread counts, the harness's
  timing, or a stage's method.
- **Minor:** a new figure or table beside the others, which leaves every existing figure
  as it was.
- **Patch:** a change to how results are shown or stored.
- **No version:** a change to the benchmark's files that changes nothing it measures,
  shows or stores, such as a CI or build fix or a test. Its pull request says so, and why.

**Who decides:** whether a change alters a figure's meaning is the author's and the
reviewer's call. CI checks only that `BENCH` and the newest entry here agree; it cannot
tell whether a change needed a new version.

**Comparing results:**
- **A figure compares only within the major version in which its meaning was last set**,
  on one runner CPU model and core count, one set of corpora, and one corpus content (its
  recorded sha256).
- **Each family of figures records the majors that redefined it** (`MEANING` in
  `bench/report.py`). The site's history joins a family's points across later majors that
  left it alone, and splits it where a major redefined it.
- **Every point keeps the version that measured it.**

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
benchmark follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Entries up
to 2.1.0 were written after the fact, from the descriptions in `bench/report.py` and their
pull requests. Until then, these versions were kept by hand, with no check in CI.

## [3.11.0] - 2026-12-31

### Added

- **Whole-output arms for the other decoders** (`examples/ab.rs`): `DECODER-whole` for pbz2,
  lbzip2, indexed_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng fills one
  buffer with the output, timed as `api_s`, as `mibz2-whole` does.
- **`bench/competitors.py`, the i9 comparison** (`just bench-competitors-…`): a released mibz2
  beside those decoders at every worker count from 1 to 20, streaming and whole output, under
  bench-release-scaling's timing contract. Its records go to `bench/competitors/` and the
  Competitor comparison page.
- **No existing figure changes:** no recipe or CI run uses the new arms. This is a minor version.

## [3.10.0] - 2026-12-17

### Added

- **`ab run --settle 0` keeps the busy check without sleeping before each run**
  (`examples/ab.rs`). Until now `--settle S` was the length of the idle sample of other
  processes' CPU use taken before every run, so `--settle 0` measured over no time at all
  (no check, or a spurious 20 s wait on one stray jiffy). Now `--settle 0` reads the other
  processes from the runs themselves: over up to the latest 2 s of the invocation's runs
  since its last sample, each run's busy jiffies less the child's CPU and the held spinner's,
  each CPU's own share where it is attributable (a CPU the run left free, or a 1-CPU run's own
  CPU less the child), the others no CPU accounts for (on the run's own CPUs: all of them
  unpinned or at full width) counted as one CPU's, and `/proc/stat`'s instantaneous runnable count. It takes the ordinary 2 s sample,
  and waits as before, only before an invocation's first run or when that window or count
  shows the others busy. It never leaves an idle gap shorter than 2 s, since a 0.2 s gap lands
  in the clock's ramp-down (docs/notebook/2026-11-28-i9-clock-modes-verdict.md).
- **`ab run --settle-at T=S,..`:** a different settle at T threads, so a recipe can pause only
  in the cells that need it (`--settle 0 --settle-at 20=2`).
- **`gate` in each record:** {kind window|sample, settle_s, span_s, runs, procs_running, why}.
- **Why:** the 2 s sample before every run was about 57 of the 0.5.33 worker-count sweep's
  63 minutes and 25 of its preflight's 28. Whether settle 0 measures as cleanly as settle 2 on
  the i9 is the frozen comparison in docs/journal/2026-12-17-settle-zero-registration.md;
  recipes switch through `bench/settle_policy.json` only after it.
- **No figure changes meaning:** a settle above 0 behaves exactly as before, and the default
  is still 2 s. `--settle 0` callers (bench/scaling.py, the ideal screen) gain a busy check
  they never had, and one 2 s sample before their first run. This is a minor version.

## [3.9.0] - 2026-11-25

### Added

- **`ab run --prespin-ms MS`** (`examples/ab.rs`): just before each child is spawned, every
  CPU this process may use is spun for MS ms. Each CPU gets one thread pinned to it, all spin
  to a shared deadline, and the held spinner's CPU is left out. The record gains
  `prespin`: {ms, cpus, pin_failed, wall_s}.
  - **Why:** bench-clock-mechanism (#145, 25 November) found the decode at 10 workers ran at
    the low clock (about 4.1 against 4.9 GHz) in 90% of runs after 0.2 s of idle and 40%
    after 1 s, and in none after a 100 ms spin on every CPU.
  - **The standard:** the Coordinator made the spin the standard warm-up for workstation
    recipes at or above the knee.
  - **The default:** off. The option is parent-only and never passed to the child, so an
    ARM@EXE build runs as before.
- **`cycles_per_ref` in each child's counters** (with `--machine-state`): cycles over
  reference cycles, null unless both counts are whole. Times the reference clock's frequency,
  it is the clock while the decode's threads ran. It's the per-decode clock that the "record
  and decompose" standard (journal §81) reads. `ab telemetry-check`'s missing-counter case
  lists it.
- **No figure changes meaning:** both are new fields beside the others, and neither is on by
  default. This is a minor version.

## [3.8.2] - 2026-11-16

### Changed

- **Each arm is built with the toolchain its own commit selects** (`.github/workflows/bench.yml`).
  The repository pins its Rust toolchain in `rust-toolchain.toml` (1.99.1). The base's worktree
  sits inside the head's checkout, where rustup would find the head's toolchain file for a base
  that has none, so the base's build now names its own: its file's channel, or the stable of the
  day for a commit from before the pin (as every build was until then). The head's build reads
  its own file. A change of toolchain is therefore measured as one, and `rust-toolchain.toml`
  is among the paths that start the benchmark.
- **The toolchains are recorded:** each arm's `rustc -vV` and `cargo -V`, in `toolchains.txt`
  (kept with the results) and in a Toolchains section of the comment.
- **No measured figure changes meaning,** so this is a patch version. When both commits pin the
  same toolchain, both arms build with the same compiler, as they always did.

## [3.8.1] - 2026-11-10

### Fixed

- **`ab summary` read a held run's CPU as the spinner's CPU number** (`examples/ab.rs`, `json_str`). It took
  the first `"cpu":` anywhere in the record, which since 3.8.0 is the nested `held_spinner.cpu`.
  The release-scaling run for 0.2.8 (release-scaling/run-20261110T122748Z) showed CPU 19.000 for
  every arm at 10 threads or fewer.
  - **The fix:** a field is read only from the record's top level, outside nested objects and strings.
  - **What was never affected:** the raw records' `cpu`, and every reader that parses JSON (the History
    page, `bench/report.py`).
  - **No measured figure changes meaning,** so this is a patch version.

## [3.8.0] - 2026-11-10

### Added

- **The held spinner, `ab run --hold-cpu N|auto [--hold-max-threads T]`** (`examples/ab.rs`;
  W1, the cold start: on the i9 a decode started after the whole machine went idle ran at
  about 2.1× the wall, and one spinner held on a spare CPU kept 30 of 30 runs fast,
  cold-start/20261110T102700Z). Off by default, for workstation runs:
  - **The spinner** is a thread of the supervising `ab run`, never a process, so it can't
    outlive it. It is pinned to its CPU, and its affinity read back and the thread seen running
    there, before the settle gate; it is held through the decode until the child is reaped,
    then stopped and joined, on an error or a panic too (it is stopped on drop).
  - **`auto`:** the last CPU of the last physical core (sysfs's `thread_siblings_list`, over
    the online CPUs) that holds none of the run's CPUs; else a CPU the run doesn't use (an SMT
    sibling of one it does); else the last CPU. An unpinned run may use every CPU, so its
    spinner always overlaps.
  - **Its accounting:** its CPU is its own, never the decoder's (the child is another
    process). The settle gate and `others_busy` take the spinner's own CPU over the same
    window off its CPU's share, so the known helper doesn't hold the gate shut; the raw
    readings are kept.
  - **The record:** `held_spinner`, only on a held run: `cpu`, `auto`, `overlap` (the held
    CPU's core shares a CPU with the run's), `decoder_cpus`, `owner` (`run`), `cpu_s` (its
    CPU, RUSAGE_THREAD), and the raw `pre_busy_raw`, `pre_one_raw` and `others_busy_raw`
    beside the accounted `pre_busy` and `others_busy`.
  - **`--hold-max-threads T`:** hold only around runs of at most T threads.
  - **Never passed to the child:** an `ARM@EXE` build without the option runs as before.
- **`ab child ARM T FILE --hold-cpu N|auto`**, for a driver that spawns the child itself (a
  gap block): the child holds its own spinner thread, started before its sampler and counters
  and stopped before its CPU is read. Its CPU is taken off the child's `cpu`, and it is left
  out of the per-thread split and of the CPUs seen (`held_spinner`, `owner` `child`).
- **`just bench-release-scaling`** holds the spinner (`auto`) around its runs of 10 threads or
  fewer, where NEW's harness has the option (bench 3.8.0 on; the console says which);
  `HOLD_CPU=off` turns it off.
- **Nothing measured on CI changes.** The bench workflow passes neither option, and without
  one no path, reading or record field changes, so this is a minor version.

## [3.7.0] - 2026-11-10

Numbered 3.5.0 on #316's branch before master's 3.5.0 (`--sysfs-state`) and 3.6.0 (`ab-child/2`)
were merged into it; renumbered at that merge, as #305's 3.6.0 was. Its content is unchanged.

### Added

Both are opt-in or a new field beside the others: no measured figure changes meaning. The
same `examples/ab.rs` change is on #305 (`cb2c233e`), whose further additions take the next
version.

- **`ab env --facts`** (`examples/ab.rs`): the machine's facts read passively, from procfs,
  sysfs, cgroupfs and `sched_getaffinity` alone. No thread is started, nothing spins and no
  perf counter is opened; plain `ab env` is unchanged. The CPUs allowed are the affinity mask
  and `Cpus_allowed_list`, which must agree. The CPU quota is that of the process's effective
  cgroup hierarchy (v2, or the v1 hierarchy holding the `cpu` controller), every level read
  up to the hierarchy's true root: `unlimited`, `limited` or `unknown` with why, in the
  representation of `parallel::cpu_quota`. The service-guarded recipe's diagnostics read it.
- **Each run's child termination** (`examples/ab.rs`, `termination`): `"success"`,
  `"exit N"`, `"signal N"` or `"unknown"`, as the parent reaped the child. Output written
  before a nonzero exit or a signal is no longer indistinguishable from a successful run. The
  service-guarded judge (`bench/service_guarded.py`) requires `"success"`, and a row without
  it is refused.

## [3.6.0] - 2026-11-10

### Added

- **The child's record, schema `ab-child/2`** (`examples/ab.rs`), for untimed exact-result and
  exact-error checks (the team screen's draft, `docs/journal/2026-11-10-team-screen-design-draft.md`
  on #334):
  - **`schema`:** `"ab-child/2"`.
  - **`err_kind`, `err_block`:** a decoder error's kind and block, from the reader's
    `mibz2::Error`. Both are null on success, or where the error carries no block. Before this,
    only the error's text (`err`) was recorded.
  - **`sha256`:** with `AB_SHA256=1` only, a streaming SHA-256 of the output beside the 64-bit
    hash; null without it.
  - **`AB_READ_BUF=BYTES`:** the child's read buffer, 4 MiB without it, as always.
- **Nothing measured changes.** `ab run` sets neither variable, so a timed child reads with the
  same 4 MiB buffer and hashes as before. The two new fields are written once, after the
  decode. A decoder error is still reported in the record, with a normal exit, as before. No
  figure's meaning changes, so this is a minor version.

## [3.5.0] - 2026-11-10

### Added

- **`ab run --sysfs-state`** (`examples/ab.rs`), ported unchanged from
  `research/run-fed-leader-ws2` (eddfcca0, where it is part of that branch's own numbering) for
  the share-nothing pricing diagnostic (`docs/journal/2026-11-10-share-nothing-pricing.md`): the
  parent's half of `--machine-state` alone. The clock (each CPU's `scaling_cur_freq`, and their
  mean), the governor, EPP and turbo of the policies holding the run's CPUs, and the package
  temperature, read from sysfs in the parent before each run is spawned and after it exits
  (`machine_pre`, `machine_post`, `t_spawn_unix_ns`, `t_exit_unix_ns`), exactly as 3.3.0's
  `--machine-state` records them, each null with its reason where it can't be read. The child is
  untouched: no counters are opened, its sampler records no CPU set, and `AB_MACHINE_STATE` is
  cleared, as without either flag. The readings are endpoint snapshots outside the run's every
  reading, not the clock during the decode. Opt-in, recorded and never judged: nothing changes
  without the flag, and no measured figure changes meaning. A branch that carries its own
  numbering of the same flag reconciles at merge, as #305's 3.6.0 did.

## [3.4.0] - 2026-11-09

### Fixed

- **The machine-state recorder's validity gaps** (the Researcher's REVIEW 6738754551, on
  #290's `examples/ab.rs` at 637ad34b). Opt-in (`ab run --machine-state`), recorded and never
  judged, as before. Nothing changes without the flag, and no measured figure changes meaning.
  - **A failed enable or disable was ignored** (`Perf::each` dropped the ioctls' return
    values). Each failure is now recorded (`perf_ctl_errors`: counter, request, errno). That
    counter's value is null, with the failure as its reason.
  - **`eff_ghz`'s multiplexing check is stated exactly.** It is null where cycles or the
    task clock was multiplexed, the two counters it divides. 3.3.0's description ("null where
    a counter was multiplexed") claimed more than its code checked. Instructions' and reference
    cycles' validity is their own: `perf_multiplexed` lists every counter that counted less
    than its enabled time. Any use of instructions with cycles (CPI) needs both.
  - **Each counter's raw time enabled and running** (`perf_times_ns`, ns, never scaled). 3.3.0
    kept only the least running share, rounded to 3 places (`perf_running`, kept, now to 6).
  - **The boundary skew:** the counters are enabled, and disabled, one after another.
    `perf_skew_ns` gives each sequence's duration and the order, so their intervals are
    known to differ by up to that much.
  - **The user-only fallback** (`perf_event_paranoid` 2 or more): `eff_ghz` is null there. The
    task clock's exclusion of kernel time isn't established: on the dev VM's kernel, a
    user-only task clock read 1.000 of a both-mode one over kernel-heavy work
    (`ab telemetry-check`'s `task-clock-modes`).
  - **Cycles over `eff_ghz` is the task clock again.** It is no independent frequency
    correction, and is never presented as one.
  - **The wording:** the counters are enabled, and disabled, one after another at the wall's
    edges, not "over exactly the region". A multiplexed counter's raw count is partial.

### Added

- **Each machine-state observation says when, over what and in which units** (Guardian D064's
  measurement limits).
  - **Beside each sysfs reading,** before and after a run:
    - its time (`t_unix_ns`, the reading's start, CLOCK_REALTIME) and duration (`read_s`);
    - each CPU's own `scaling_cur_freq` in kHz by CPU id (`cpu_khz`, with `cpu_khz_why` for any
      CPU that can't be read);
    - each cpufreq policy's id, CPUs, driver, governor and EPP (`policies`), raw;
    - the ACPI platform profile;
    - the run's own `t_spawn_unix_ns` and `t_exit_unix_ns`, so each reading's distance from the
      run is explicit.
    - The 3.3.0 mean (`freq_mhz`) is kept. It is a mean over the allowed CPUs at one moment, a
      policy's requested or reported frequency there, not the clock during the run.
  - **In the child, with the counters:**
    - reference cycles (`ref_cycles`), raw. A constant-rate count grows with elapsed on-CPU
      time; it does not remove a slowdown;
    - the counters' coverage (`perf_coverage`);
    - the CPUs the child may run on (`cpus_allowed`, from `/proc/self/status`);
    - the process's voluntary and involuntary context switches across the timed region
      (`ctxsw_voluntary`, `ctxsw_involuntary`, the sampler's own included);
    - the CPUs the sampler saw the run's threads on (`cpus_seen`: each thread's last CPU at
      each 10 ms sample, a sample and not an account).
  - **`ab sample [--count N] [--interval S]`:** untimed and read-only. Exactly N readings
    (default 10) S seconds apart (default 1), one JSON line each. Unlike `ab settle` it
    judges nothing: it never stops early, waits for no condition, and never fails, so its
    length is fixed before it starts.
  - **`ab telemetry-check`:** the recorder's own check, registered and frozen
    (`docs/journal/2026-11-09-telemetry-check-registration.md`; Guardian D065). One JSON line
    a case: PASS, FAIL, OBSERVED, UNAVAILABLE or INCOMPLETE. It exits 1 if any case FAILs,
    else 3 if any is INCOMPLETE, else 0. The cases:
    - a failed enable and disable;
    - a counter that can't be opened;
    - the multiplexing predicate;
    - live multiplexing, with the extra counters attempted, opened and enabled counted, and
      "not exercised" where none was multiplexed;
    - the user-only fallback, forced;
    - the task clock's modes, every control and read checked, a ratio only from valid whole
      readings, beside the thread's own system-time share;
    - the software task clock's region coverage;
    - each counter's inheritance on its own, software and hardware. The count with the work in
      a thread started inside the region must be at least 10 times the count with it in a thread
      started before, so a counter whose inheritance is removed fails.

    Where a reading failed decides its case's status (Guardian D066): an event that couldn't be
    opened is UNAVAILABLE, but a control or read failure after opening is INCOMPLETE. That holds
    in either inheritance region, and in `multiplex-live` before multiplexing is judged. Each
    failed reading carries its stage. The hardware counters' region coverage is not validated. Each spin has a 10 s wall-time
    deadline, with checked CPU accounting. A case without its events is UNAVAILABLE, never
    PASS.
  - **`just bench-telemetry-check`:** that check once, on a workstation, as one bundle.
    - Its exit follows the check (CHECKED 0; FAILED or REFUSED 1; INCOMPLETE 3) through the
      bundle and `just submit`, which still submit it. `bench/test_telemetry_check.py` checks
      this end to end with stand-ins, in CI's `submit` job.
    - It runs the executable Cargo reports building, never a guessed path, and records its
      SHA-256 and the toolchain.
    - It refuses uncommitted or unfrozen inputs, and is bounded by `timeout 300`.
  - **`report.py machine`** shows the reference cycles, the counters' least share running,
    the allowed and seen CPUs, and each run's counter faults. Its labels say what each column
    is ("cycles/task-clock GHz", "scaling_cur_freq mean"), not "the effective clock".
- **Overhead, with the flag only:** a fourth counter (reference cycles), cloned for each
  thread as the other three are; two `getrusage` calls and one `/proc/self/status` read in
  the child, outside the wall's region; and, in the sampler, one more field parsed from the
  `stat` it already reads. Inside the timed region the counters' context-switch cost grows
  with the counter count. That cost is untested on real hardware: the dev VM has no PMU.

## [3.3.0] - 2026-11-09

### Added

- **The machine's state beside each run, recorded and never judged** (`examples/ab.rs`'s
  `machine` module, `bench/report.py`'s `machine_state`). Opt-in: only `ab run
  --machine-state` records it; without the flag no record, and no timed path, changes, and
  `ab run` clears `AB_MACHINE_STATE` on its children so an inherited one never turns the
  counters on. No frozen recipe passes the flag. Why: 41 of the 140 runs of
  `run-fed-leader/20261109T080633Z` (#270) took twice the wall with every thread's CPU
  doubled, consistent with a halved clock, and nothing recorded the clock.
  - **In the child, over exactly the region its wall is:** `cycles` and `instructions`
    (perf's hardware events) and `task_clock_s` (the counted threads' CPU time),
    `perf_event_open` on the child, inherited by every thread it starts. They are opened
    disabled before the region, enabled just before its clock starts, disabled just after it
    stops, and read after. Cycles count user and kernel mode where `perf_event_paranoid`
    allows it, else user mode only (`perf_scope`). `eff_ghz` is cycles over the task clock,
    null where a counter was multiplexed (`perf_running` below 1). The parallel arms'
    sampler starts before the counters open and is never counted. A program's arm
    (`lbzip2`, `indexed_bzip2`, `bz2ng`) is not counted.
  - **In the parent, before the run starts and after it ends,** outside the run's other
    readings: `machine_pre` and `machine_post`, each with the mean `scaling_cur_freq` over
    the run's CPUs, the governor and energy-performance preference of the cpufreq policies
    holding them, the turbo state (`intel_pstate/no_turbo` or `cpufreq/boost`), and the
    package temperature (thermal zone `x86_pkg_temp`, else hwmon `coretemp`'s package, else
    `k10temp`'s Tctl).
  - Every field is null with a `<field>_why` reason where it can't be read: never a guess.
  - **Overhead, with the flag only:** a few syscalls in the child outside its region
    (opening, enabling, disabling and reading the counters: in its process CPU, not its
    wall; the counters count the tail of the enables and the head of the disables). Inside
    the region: the kernel clones the three counters for each thread the decode starts,
    and saves and restores them at each context switch of a counted thread. The parent's
    sysfs reads fall outside every reading of the run.
- **`ab env`'s `machine` field:** the cpufreq driver, governor, EPP and turbo state over
  every policy, `perf_event_paranoid`, and whether perf can count cycles here (and in which
  mode), or why not. Always printed; `ab env` times nothing.
- **`ab settle [--seconds N] [--interval S]`:** untimed. It samples the clock (the mean over
  the allowed CPUs) and the package temperature every S seconds (default 1) until both
  hold within the registered tolerance over the last 5 samples: the clock within 3% of the
  window's mean and the temperature within 2 °C (max − min). It stops after N seconds
  (default 120), prints one JSON line, and never fails: `settled` is null with a reason
  where neither can be read. Recipes may call it before round 0; no frozen recipe does.
- **The report's machine-state table** (`summary`'s `machine_state`, and `report.py machine
  RUNS.jsonl`, one row a run, for any recipe's runs file). It shows the measured cycles a
  byte and the effective clock beside the wall, and the clock and temperature before and
  after. It feeds no verdict: the assessment, the figures and the accounting read nothing
  from it (bench/test_report.py checks they're unchanged). The existing "cycles a byte at
  the reported clock" figures are unchanged and still modelled from `/proc/cpuinfo`'s clock.

## [3.2.3] - 2026-11-06

### Added

- **Every thread each run's child ran, busy or not** (`examples/ab.rs`, `observed_threads`).
  The sampler's `thread_cpu` is the child's own report, and lists only the threads that ran
  more than 2% of the busiest's CPU, so it can't show a team's idle helper. Now the parent
  `ab` reads the names of every thread each child runs from `/proc`, every 5 ms
  (`AB_CENSUS_MS`), the same way for every arm, including a base build's own `ab`, which
  records no such list itself. The three-team policy's A/B (`bench/policy_ab.py`) reads each
  run's plan from both. This is a change to what is stored. Every figure keeps its meaning:
  the census runs in the parent, outside the child whose figures are reported.

## [3.2.2] - 2026-11-06

### Fixed

- **A merge whose head was also benchmarked by a dispatch is linked** (`bench/links.py`).
  A dispatch given a base, such as a cross-model check, runs as a pull request and uploads
  the same `bench-pr-<head>` artifact as the pull request's own run. `sync` took the newest
  artifact, found a `workflow_dispatch` run and left the merge unlinked, so #207 broke the
  history's chain. It now takes the newest artifact from a successful `pull_request` run.
  This is a change to what is stored. Every figure keeps its meaning.

## [3.2.1] - 2026-11-05

### Added

- **Each merged pull request's paired benchmark is kept** (`bench/links.py`,
  `.github/workflows/bench-links.yml`). Its last run's head against base, on one runner, is
  stored as a link of the history's chain in the results store: `links.jsonl`,
  `pr/<commit>.json` and `pr-raw/<commit>.jsonl`.
  - A push to master links its own merge. A dispatch links every earlier merge whose
    artifact is still kept (90 days).
  - Nothing is measured again: the figures are the pull request's own runs.
  - This is a change to what is stored. Every figure keeps its meaning.

## [3.2.0] - 2026-10-29

### Added

- **libsais in the kernels' table:** libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, its
  inverse BWT for bzip2's cyclic BWT, beside mibz2's and bz2ngrs's kernels.
  - It is built single-threaded from its pinned, SHA-256-checked source
    (bench/libsais.sh), the same commit and flags as the cooperative pilot's, without
    OpenMP.
  - It takes the counts from MTF, as mibz2's build does, and is timed as one call a
    block. Its build and walk are inside that call, so only its total is shown.
  - It is an inverse BWT, not a bzip2 decoder, so it's in the kernels' table only, never
    in the decoders' figures or the Alternatives chart.

Every existing figure is as it was.

## [3.1.0] - 2026-10-29

### Added

- **Two alternatives, on master and from the Actions tab:**
  - `bz2ngrs`, Softleif's safe-Rust port of bz2-ng (`DecompressReader`), at a pinned
    commit, in bench/alternatives' build of the harness;
  - `bz2ng`, bz2-ng's C, its `bzip2 -dc` built at a pinned commit and read through a pipe.
  - Both are single-threaded, so they run at 1 thread only, as libbzip2 does.
- **The inverse BWT alone, mibz2's against bz2ngrs's** (`kernels` in bench/alternatives;
  `--kernels` in bench/report.py): a table beside the stage table, on master and from the
  Actions tab only.
  - Both kernels run on the same Wikidata blocks on one CPU, with the build, the walk
    and the output's assembly timed apart, after a check that they give every block the
    same bytes.
- **examples/ab.rs's one-shot arms**, `mibz2-oneshot` and `bz2ngrs-oneshot` (the file
  read whole, then decoded into one Vec), for bench/compete.sh. They're not in the
  workflow's arms.

Every existing figure is as it was: the new arms and the table sit beside them.

## [3.0.0] - 2026-10-28

### Added

- **Resources, beside the decoder's figures** (`resources`, `paired_resources` and
  `assessment` in bench/report.py), on the Wikidata blocks:
  - CPU per byte at each thread count;
  - its **amplification**: CPU at N threads over the same build's at 1, paired by round.
    1× means no extra CPU for the same bytes. Rising, it means the work costs more as
    threads are added, from stalls, sharing or synchronisation;
  - parallel efficiency;
  - each build's best thread count;
  - the threads' mean run-queue wait;
  - the CPU the per-thread split leaves unattributed.
- **On a pull request:**
  - head's amplification over base's, at each thread count;
  - best against best;
  - a one-line **assessment** from four comparisons declared in `assessment`: speed (best
    against best), CPU per byte at the most threads, amplification, and peak RSS at the
    most threads. It says whether the run could answer (parity, accounting, throttling),
    and when a change needs a machine with more cores.
  - Nothing in it fails CI, except the outputs and the accounting's own check.
- **2-thread runs, pinned to one CPU a core** (`ab run --spread`). On CI's runners (4 CPUs
  on 2 cores) they are two cores' worth, so their amplification is free of SMT. The
  4-thread runs share each core's two siblings, as before.
- **Recorded per run:**
  - the CPUs a run was given (`cpus`);
  - the threads' run-queue wait (`runq_s`, from schedstat);
  - the sampler's own CPU and CPUs (`sampler_s`, `sampler_cpus`);
  - the cgroup's CPU throttling over the run (`throttled_n`, `throttled_ms`; null where
    unreadable);
  - the system's CPU pressure stall time (`psi_cpu_ms`, PSI; null without it). A CPU
    stall is waiting for a CPU, never a core waiting on memory.
- **`AB_SAMPLE_MS`:** the sampler's interval (default 10; 0: no sampler). The Actions tab's
  `base_sample_ms` input sets it for the base arm, so a run with the base set to head
  measures the sampler's own cost to the decode.
- **Each thread count's placement, as a row label:** "pinned to CPU 1", "CPUs 0,2, one a
  core", or "all 4 CPUs, sharing SMT siblings".
- **`ab env`:** the CPUs allowed, their physical cores, the cgroup's CPU quota, and a check
  that the run-queue counter counts (threads twice the CPUs spin for 0.3 s).
- **The CPU accounting's own check** (`accounting`): on this build's runs, the per-thread
  split never holds more than the process's total, getrusage over every thread. Failing
  it fails the run, as broken instrumentation.

### Fixed

- **The arms' order now alternates (`arm_order` in examples/ab.rs).** Before, a round's order
  was rotated a step and then reversed in every other round. With two arms the reversal
  undid the rotation, so on every pull request since 1.0.0 head ran before base in every
  round, at every thread count.
  - An A/A run on CI (#69: one commit as head and as base, 10 rounds, EPYC 9V74) measured
    the first-run arm at:
    - wall 1.8% faster at 1 thread (−3.2%, −0.4%) and 2.3% faster at 2 (−4.1%, −0.5%);
    - CPU 2.4% lower at 4 threads (−3.5%, −1.3%);
    - 7 of 42 head-over-base rows excluding no change, against about 2 by chance;
    - an assessment of "Better (CPU cost)" for no change at all.
  - Over 2 × arms rounds, each arm now runs in each position equally often, with a test.
  - **Past head-over-base verdicts within a few percent may lean toward head.** Larger
    ones stand.

### Changed

- **The decoder's figures are redefined (`MEANING`: decoder [1, 3]).** The per-thread
  sampler now samples every 10 ms instead of every 50 ms, and it is kept out of the run.
  - **Why the old split was short.** At 50 ms, mibz2's workers, which end when the jobs
    run out before the reader's last block, each lost up to 50 ms. That was 0.1-0.35 s a
    run, never missing from the CPU total but missing from the split and from the
    whole-dump model's workers: about 14% of the workers' CPU on CI's 4-thread Wikidata
    runs. At 10 ms the split's shortfall is 4-9%, now shown as unattributed.
  - **Kept out of the run.** The sampler moves itself off the CPUs a run is pinned to, so
    it never preempts a pinned decode, and its own CPU (RUSAGE_THREAD, exact) is left out
    of the run's CPU.
  - **The decode's clock starts only once the sampler has moved.**
  - **Measured on CI** (`base_sample_ms=0`: the same commit sampled and unsampled):
    - wikidata within noise at 1/2/4 threads (+1.6%, −1.5%, +2.4%, intervals about ±4%);
    - before that handshake, the 12 ms `onebyte` runs were +9.8% at 1 thread.
  - **A 1-thread run of an in-process arm runs no sampler at all.** After the handshake,
    sampling still cost 12 ms single-threaded runs +4.7–17% in wall (`runs`, `onebyte`),
    though wikidata stayed within noise (+0.6%, +0.7%, +1.2% at 1/2/4 threads, its CPU at 4
    threads +0.2%). Its split is its own thread's CPU, and its run-queue wait is its own
    schedstat.
  - **On a 2-core runner a 2-thread run's other CPUs are its own cores' SMT siblings,** so
    there the sampler shares the workers' cores.
  - **What that removes.** Kept in, at 10 ms, it cost the 1-thread runs +1.0% (+0.4%,
    +1.7%) in wall and CPU on #69's first bench. Before 3.0.0 the sampler's smaller cost
    was in every run's CPU. Runs on every CPU (4 threads on CI) still share their CPUs
    with it.
- **A thread is keyed by its id alone, its name read with its CPU from one `stat`.** A name
  read apart could come back empty as a thread ended, which made a second entry for the
  same thread and counted it twice.
- **The CPU split table shows the unattributed CPU.** A base built before 3.0.0 still
  samples every 50 ms, so on such a pull request its split and the model undercount its
  workers against head's.

## [2.1.1] - 2026-10-27

### Changed

- **The site's history joins a family of figures across majors that left it alone**
  (`MEANING`, `docs/scripts/bench_history.py`).
  - The decoder's own figures (throughput, CPU time and peak RSS, by corpus and thread
    count) were set at 1.0.0 and redefined by no later major. So their 1.x and 2.x points
    share a line, on one runner model and core count and one set of corpora.
  - The stage table's figures were redefined at 2.0.0, so they stay split.
  - Every point still records the version that measured it.
- **The history joins a corpus's points only where its content is the same** (its recorded
  sha256, `line_key`).
  - `text` is generated from this crate's own sources (`tests/common/mod.rs`), so its bytes
    change with them: in the seven records, seven contents, 778–982 KB compressed. Its
    points were one line before, and are now each a point of their own.
  - The other six corpora are the same bytes in every record, and keep their lines.
  - A pull request's head and base still decode one generated `text`, so its comparison
    stands.
- **This changelog,** moved from `bench/report.py`'s docstring. CI now checks that
  `BENCH` matches its newest entry (`bench/test_report.py`).

No figure is measured differently. On the seven records, the history keeps its
98 points, each with its values and interval, and shows them as 50 lines in 3 classes,
not 56 lines in 4.

## [2.1.0] - 2026-10-27

### Added

- **The room walk's segment assembly**, timed on its own: a row within the walk's in
  the stage table (#49, for #48).
  - The walk's row still counts the assembly, so every existing figure is as it was.
  - `bench/stages.py` and the report read a stage only where a build has it, both ways
    round, with `bench/test_report.py` as its test.

## [2.0.0] - 2026-10-27

### Changed

- **The stage table's figures change meaning** (#47). `examples/phases.rs` decodes the
  file in decode order, each stage timed as it runs and its fastest pass kept, with the
  other walks in passes of their own.
  - Before, each stage kept its best of repeats on the same block, and the walks ran back
    to back on it: a warm state no decode reaches (`docs/journal/2026-10-27-walk-sweep.md`).
  - **The decoder's own figures are measured as before.**
  - At the time, the history restarted every series at 2.0.0, as it did at any major.
    2.1.1 joins the decoder's series across it again.

## [1.2.0] - 2026-10-27

### Added

- **The stage table** (#35): each stage's cycles a byte on the Wikidata blocks at
  1 thread, from `bench/stages.py`'s runs of `examples/phases.rs`. On a pull request it
  shows head over base per stage. Every existing figure is as it was.

## [1.1.0] - 2026-10-27

### Added

- **Every alternative on master's run** (#26), each arm classed as block-parallel or
  single-threaded (`parallel`). A single-threaded arm runs at 1 thread only, and its
  1-thread runs stand, marked, in every thread count's figures.

## [1.0.0] - 2026-10-27

### Added

- **The benchmark** (#11): the decoder timed on each pull request against its base, and
  on master against pbz2 and lbzip2. Throughput, CPU time and peak RSS, by corpus and
  thread count, paired by round.
