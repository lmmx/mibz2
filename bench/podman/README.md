# Rootless Podman housing for workstation experiments

The workstation queue can run every experiment inside a rootless Podman container, so that
code an agent wrote at an exact pin can reach only the directories the housing mounts. Host
directories that are not mounted (your home, other checkouts, keys, credential stores, sockets,
the workstation's own scheduling state) are not visible to it at all, and cannot be damaged by
it, even by accident. It is off until you turn it on; with it off, nothing changes.

It follows the lockdown of [lmmx/claude-container](https://github.com/lmmx/claude-container)
(read at `777d00e37339922a22d6cb54c7223e67d49c6d90`: `assets/compose.yml`, `src/compose.rs`,
`src/mounts.rs`, `src/host.rs`): rootless Podman, `cap_drop: ALL`, `no-new-privileges`, a PID
limit, explicit mounts only, and a configurable memory limit that the runner emits only when the
host can enforce it. Two things differ on purpose. Where claude-container warns and runs without
a memory limit it cannot enforce, the housing refuses to run. And there is no network, proxy,
authentication or Claude Code: experiments are offline.

Frozen acceptance tests: [ACCEPTANCE.md](ACCEPTANCE.md). Implementation: [housing.py](housing.py)
(host side), [coop_inner.py](coop_inner.py) (inside, cooperative calls only),
[Containerfile](Containerfile) (the image).

## The trust boundary

| trusted: runs on the host | untrusted: runs only in the container |
|---|---|
| `bench/run-queue.sh` (the queue) | the pin's Justfile recipes (`just <recipe>`) |
| `bench/await-submit.sh` (the waiter) and the machine lock | everything those recipes run: build scripts (`build.rs`), cargo, benchmarks, helpers |
| exact ready-pin, hold and queue-row checks | the pin's measurement procedure (`bench/coop_measure.py` at the pin) |
| the `ran/` markers, receipts and evidence submission (`submit.sh`) | |
| the cooperative driver (`cooperative.py`): batch state, `inflight`/`resumable`/`complete` markers, budgets, bundles | |
| the housing itself (`housing.py`) | |

Trusted code is the reviewed runner on origin's default branch, never the pin's copy: the waiter
reads `bench/podman/housing.py` from the default branch and snapshots that branch's `bench/` and
`frontier/tools/experiment_lifecycle.py` into a temporary runner directory, which is what runs
on the host (and is mounted read-only in the container for the cooperative inner calls). The
pin's code is never executed on the host, and the container never receives the lock, a receipt,
a credential or the host checkout.

Housed, the host is also careful not to let the pin's *configuration* steer a host tool:

- the workstation checkout is never checked out at the pin (it stays where it was), so no host
  rustup, cargo or git reads the pin's `rust-toolchain.toml`, `.cargo/config.toml` or
  `.gitattributes` there;
- the exact-pin clone is made by fetching objects into a fresh repository, never by hardlinking
  the checkout's object files (which the container could otherwise rewrite in place), with no
  hooks and neither the owner's global nor the system git configuration;
- after a container has used the clone, the host never runs git in it again (its `.git` is
  writable from inside); it reads the clone's read-only working tree only as data (the plan,
  registered inputs and lockfiles, each refused unless a regular file);
- the cooperative driver's git and submission run in the workstation checkout, and the
  toolchain record in a bundle is the container's own report, not a host `rustc -vV`;
- no container has a network, ever: dependencies are vendored by the host (below). The experiment cannot
enforce or relax its own isolation: every flag, mount and limit is set by the host and checked
from inside the container before anything is marked as run.

What housing does not change: the pin's code still measures itself, so the integrity of a
result still rests on the reviewed pin and the frozen registration (as it always has). Housing
protects the machine and everything on it from the experiment.

## Deploying it (owner)

1. **Rootless Podman with cgroups v2 and delegated controllers.** `podman info` must show
   `rootless: true` and `cgroupVersion: v2`, and `cgroupControllers` must include `memory` and
   `pids` (and `cpu`, which most systems delegate by default). If `memory` or `pids` is missing,
   delegate them to your user's systemd instance, for example with
   `/etc/systemd/system/user@.service.d/delegate.conf` containing
   `[Service]` / `Delegate=cpu cpuset io memory pids`, then `systemctl daemon-reload` and log in
   again. (This is a host configuration change; the housing never makes it for you. Without it,
   the housing refuses to run rather than run without the limit.)
2. **Build the image**, once and again whenever `bench/podman/Containerfile` changes (its tag
   carries the file's digest, so a stale image is refused, not silently used):
   `just housing-image`. This is the only step that needs the network, and it runs no
   experiment code.
3. **The toolchain**: the pin's `rust-toolchain.toml` channel must already be installed on the
   host (`rustup toolchain install 1.99.1`): the housing mounts exactly that toolchain directory
   read-only and never installs one.
4. **The corpora**: prepare them natively as before (`bash bench/corpus.sh` in the workstation
   checkout); the housing mounts the checkout's `corpora/` read-only. If a corpus file is a
   symlink to elsewhere, mount its target explicitly with `extra =` (below); nothing widens to a
   parent directory automatically.
5. **Configure** `${XDG_CONFIG_HOME:-~/.config}/workstation/housing`:

   ```ini
   backend = podman
   memory = 32g
   ```

6. **Verify** on the workstation, before queueing anything housed:
   `just housing-acceptance` runs the real containment tests (part C of ACCEPTANCE.md) with
   synthetic sentinels in a scratch directory. Every test must pass, not skip.
7. Run the queue exactly as before: `just workstation-queue [...]`. Each housed dispatch prints
   the effective regime and every mount (`housing:` lines in the waiter's log).

To turn it off: `backend = native` (or delete the file). For one invocation:
`WORKSTATION_HOUSING=native just workstation-queue`.

## Configuration

One `key = value` per line; `#` starts a comment; an unknown key, a repeated key or a malformed
value refuses dispatch (exit 5, nothing run).

| key | default | meaning |
|---|---|---|
| `backend` | `native` | `podman` turns the housing on |
| `memory` | **none: required** with `podman` | the container's RAM limit. `<integer>[b\|k\|m\|g\|t]`, binary units (`1g` = 1024³ bytes; a bare number is bytes); fractions are refused (write `1536m`, not `1.5g`). `none` runs without a memory limit, and only when written. |
| `swap` | `0` | swap the container may use on top of `memory`, same units. `0` means none: the container is OOM-killed at `memory` instead of swapping, which keeps a benchmark from silently paging. Podman receives `--memory=M --memory-swap=M+S`; the container's own `memory.max` and `memory.swap.max` must then read `M` and `S` or dispatch refuses. With `memory = none`, swap must stay `0`. |
| `pids` | `4096` | the container's process and thread limit (64 to 1000000) |
| `image` | `localhost/mibz2-housing:<12 hex>` | another image reference, if you build your own |
| `toolchain` | from the pin's `rust-toolchain.toml` | an explicit toolchain directory |
| `inputs` | `corpora` | comma-separated repository-relative directories mounted read-only at `/work/<name>` (absent ones are skipped; symlinks refused); `none` for none |
| `extra` | none | an absolute host path (repeatable) mounted read-only at `/inputs/<basename>`; it must be canonical (no symlink in it) and may not be `/`, your home or any ancestor of it, the workstation state or config directories, a credential directory or a system directory |

Environment overrides: `WORKSTATION_HOUSING` (backend), `WORKSTATION_HOUSING_MEM`,
`WORKSTATION_HOUSING_SWAP`.

**Memory for this workstation.** The i9-10900K has 128 GB (4 × 32 GB). mibz2's primary workload
decodes an 11.9 MB corpus to 210 MB; its parallel decoder's footprint is a small multiple of
that, and the largest consumer is a release build with optimisation, a few GB at most. `32g`
with no swap leaves a wide margin for builds and any recipe, and still keeps a runaway
experiment (the notebook records a 1,522-byte input that ate 1.27 GB) from touching the
host's other work. It is your setting: there is no default, and a recipe that needs more fails
inside the container (OOM, exit 137) rather than degrading the host.

## What the container sees

| path | source | mode |
|---|---|---|
| `/work` | a clean clone of the checkout at the exact pin, made by the host: the pin's ancestry, tags, `origin/bench-data` and any registered role pins, fetched into a fresh repository (never hardlinked); no remote | read-only |
| `/work/.git` | that clone's own repository, so a recipe can `git worktree add` a registered baseline under `target/`; the host never runs git in it after a container has used it | writable |
| `/work/target` | the attempt's build and bundle directory | writable |
| `/out` | the launch's output (results, the bundle list) | writable |
| `/runner` | the trusted default-branch runner snapshot | read-only |
| `/opt/rust` | the pin's exact toolchain directory | read-only |
| `/cargo` | the attempt's own `CARGO_HOME` (never your `~/.cargo`), its config rewritten by the host at each launch to use only `/vendor`, offline | writable |
| `/vendor` | the host-vendored crates, `${XDG_CACHE_HOME}/mibz2/workstation/housing/vendor` | read-only |
| `/work/corpora` (inputs) | the workstation checkout's `corpora/` | read-only |
| `/inputs/<name>` | each `extra` | read-only |

Never mounted: your home, the whole XDG state or config root, the machine lock, `ran/` markers,
receipts, logs, the host checkout and its `.git`, other repositories, SSH keys and agents, Git
credential stores, GPG, `gh` configuration, `$XDG_RUNTIME_DIR`, the Podman or Docker socket and
the host root. The environment is a fixed list (`HOME=/tmp`, `PATH`, `CARGO_HOME`,
`CARGO_NET_OFFLINE`, `RUSTUP_AUTO_INSTALL=0`, `LANG`, `TZ`, `WORKSTATION_HOUSED=1` and what a
launch names, such as `SUBMIT_BUNDLES`); nothing is inherited from yours, and Podman's own proxy
pass-through is off (`--http-proxy=false`). The probe refuses any variable beyond that list and
the few Podman adds (`HOSTNAME`, `container`).

Flags on every container: `--network=none --http-proxy=false --cap-drop=ALL
--security-opt=no-new-privileges --pids-limit --userns=keep-id --read-only --pull=never --rm
--init`, the memory pair, and labels `mibz2.housing=1`. Never: `--privileged`, a host PID or
network namespace, added capabilities, a CPU quota or placement (`--cpus`, `--cpuset-cpus`), the
host environment or inherited file descriptors. Under an enforcing SELinux, mounts carry the
shared `z` label, as claude-container does (`Z` is never used: it would relabel your directory
privately).

**Dependencies** never give the pin a network. Before any of the pin's code runs, `housing.py`
itself reads every `Cargo.lock` in the exact-pin clone as data, downloads each crates.io
package it names from `static.crates.io` (on the host, through your normal proxy settings),
checks it against the lockfile's sha256, and unpacks it into the vendor store in cargo's
directory-source layout. The store is read-only to every container, so one attempt cannot change
what another builds; the attempt's own `CARGO_HOME` points cargo at it, offline. (A `cargo fetch`
in a networked container would not do: cargo reads the pin's `.cargo/config.toml` there, which
can name a program to run.) Git or other non-registry dependencies are not vendored: they are
listed as warnings, and a build that needs one fails offline.

## Before anything runs

For each dispatch, after the exact-pin, hold and queue-row checks and with the machine lock held,
but before the `ran/` marker and before the started receipt, the waiter:

1. reads the configuration (malformed: refuse);
2. checks `podman info`: rootless, cgroups v2, the needed controllers delegated (else refuse);
3. finds the image by its tag and records its id (missing: refuse; nothing is pulled);
4. resolves the toolchain directory (missing: refuse; nothing is installed);
5. makes the exact-pin source, plans and checks every mount (refusals above);
6. removes any container still carrying the housing's label: with the machine lock held, it can
   only be an orphan of a killed waiter (native dispatches sweep too, when Podman is installed);
7. vendors dependencies (above);
8. runs a probe container with the exact experiment flags, which reports from inside its own
   cgroup and namespaces; dispatch refuses unless `memory.max`, `memory.swap.max`, `pids.max`
   equal the configuration, `cpu.max` has no quota, the affinity equals the waiter's, every
   capability set is empty, `NoNewPrivs` is 1, the uid is yours, only `lo` exists, the
   environment is exactly the housing's, and the mount table is exactly the plan with the
   planned modes, plus Podman's own pseudo-filesystems (by filesystem type) and generated files.
   (With `memory = none`, or without a delegated `cpu` controller, an absent cgroup file reads as
   no limit and no quota.)

A refusal at any of these steps exits 5 with nothing marked, published or run, so the entry is
simply not run (and a later dispatch tries again once you have fixed the cause). Nothing falls
back to native execution while the configuration says `podman`: the waiter refuses, the queue
refuses entries of a repository whose default branch has no housing support, and a manual
`just submit` refuses unless you set `WORKSTATION_HOUSING=native` for that invocation.

## Lifecycle

- **Atomic recipe**: `just <recipe> [args]` runs in the container from `/work`; the one bundle
  it made (listed by `bench/bundle.sh`, under `/work/target` only, a regular file) is copied out,
  given `housing.json`, and archived by the trusted `submit.sh` with the usual
  started/evidence/ended receipts. A missing or ambiguous bundle fails the run without
  submitting and keeps the whole staging directory for inspection; a failed submission keeps the
  bundle in
  `${XDG_STATE_HOME}/mibz2/workstation/housing/<recipe>-<pin>/bundles/` for
  `WORKSTATION_ATTEMPT=<attempt> just submit-bundle <path>`.
- **Cooperative recipe**: the trusted driver keeps the batch state and markers on the host and
  calls the container for preparation (`prepare_batch`), measurement (`measure_batch` or the
  registered commands) and facts (affinity, executable digests). One batch per launch, yield and
  resume at the same pin and attempt, partial and final bundles exactly as natively. The housing
  regime is part of the attempt's identity, so resuming under another regime (native, another
  memory limit, another image) is refused rather than pooled.
- **Failure**: a container that dies or times out during measurement leaves the host's
  `inflight` marker, so the attempt is not measured again; a launch that fails after the marker
  is a failed run of that attempt, never a retry. Stopping the waiter (SIGTERM, SIGINT, SIGHUP)
  forwards the signal to the housed child at once, which removes the container; a container
  orphaned by a SIGKILL is removed at the next dispatch, housed or native.
- **Evidence** records the regime: every housed bundle carries `housing.json` (image and id,
  Podman version, runner commit, memory and swap, PID limit, every mount point and mode (never
  a host path), affinity, CPU quota, online CPUs, `perf_event_paranoid` and whether software and
  hardware counters opened).

## Measurement: not assumed equivalent

The container shares the host kernel and has no CPU quota or placement, and its affinity and
topology are verified equal to the waiter's, but it is not assumed to measure the same as a
native run: filesystem layers, the memory cgroup's accounting and reclaim, seccomp and the
missing privileges can all matter. Known differences:

- **Counters**: Podman's default seccomp profile may refuse `perf_event_open`; the probe records
  whether software and hardware counters open. Recipes that need `sudo`, MSRs or `turbostat`
  cannot run housed (no privilege is ever granted); run them natively by explicit choice.
- **Network**: none; a recipe that downloads anything (a corpus, a Python package) fails housed.
- **Writes**: only `/work/target`, the clone's `/work/.git`, `/out` and `/tmp` are writable; a
  recipe that writes elsewhere in the checkout fails visibly.
- **Git**: the clone has the pin's ancestry, the tags, `origin/bench-data` and any registered
  role pins, but no other branch and no remote; `git fetch` fails. A recipe whose baseline is
  neither an ancestor of the pin nor a registered role cannot build it housed.
- **Grid verification**: the trusted driver verifies a final cooperative grid with the default
  branch's `coop_measure.py`; a pin that changed the grid's semantics is refused at its final
  bundle (after measuring), so change both together.

A paired native/container diagnostic (identical pin, workload, toolchain and thread budget, a
finite cap and an interpretation rule registered before it runs) must establish whether the
housing moves the decoder's figures before housed and native results are compared. Until then,
keep housed and native evidence in separate regimes (which the identity enforces for cooperative
attempts and `housing.json` records for every bundle).
