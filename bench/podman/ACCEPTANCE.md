# Podman housing: frozen acceptance tests

Claim `workstation-podman-housing`, frozen 4 December 2026 before any implementation file was
written. These tests decide whether the housing is accepted. Changing one after implementation
starts needs a recorded reason in this file's history; a failing test is fixed in the
implementation, never by weakening the test.

Two layers, because only one of them can run without the workstation:

- **H (hermetic)** — `bench/test_podman_housing.py`, run in CI and in any checkout. The real
  waiter, runner, cooperative driver, bundling, submission and receipts run against a scratch
  origin. Podman itself is a stand-in (`bench/podman/fake_podman.py`) that records every argv,
  rejects any flag outside the housing's vocabulary, and executes the command natively with the
  container's paths rewritten to their host sources. It proves wiring and lifecycle, never
  containment.
- **C (containment)** — `bench/test_podman_containment.py`, run on a host with rootless Podman
  and the housing image (the workstation), with `MIBZ2_PODMAN_ACCEPTANCE=1`; skipped otherwise,
  and a skip is never a pass. Real containers, harmless synthetic sentinels in a scratch
  directory, no real personal directory and no destructive host operation.

## C: containment (real rootless Podman)

C1. A sentinel directory and file created outside every allowlisted mount, next to an
    allowlisted one (sibling), above it (parent) and in the scratch home, cannot be read, listed,
    stat'ed or modified from the container: not by absolute path, by `..` from a mount, by a
    symlink planted inside a writable mount pointing at it, via `/proc/1/root`, `/proc/self/cwd`
    or `/proc/<host pid>/`, nor through any inherited mount.
C2. No secret or socket source is present: no `$HOME`, `~/.ssh`, `~/.gnupg`, `~/.config/gh`,
    `~/.git-credentials`, `$SSH_AUTH_SOCK`, `$XDG_RUNTIME_DIR`, Podman or Docker socket, and the
    container environment contains only the housing's allowlisted variables (no `GH_TOKEN`,
    `GITHUB_TOKEN`, `SSH_AUTH_SOCK`, or the host's `HOME`). Checked by path and name only; no real
    credential is opened.
C3. Required inputs work: the exact-pin source is readable at `/work` and is at the pin; the
    toolchain runs (`rustc -vV`, `cargo -V`); the declared repository inputs are readable; the
    writable target and output directories accept writes that appear on the host, owned by the
    invoking user.
C4. Mount modes are enforced: writes to `/work`'s working tree, the toolchain, the runner
    snapshot and every read-only input fail with EROFS or EACCES and leave the host bytes
    unchanged; the host checkout's `.git` is unchanged. (Amended 4 December 2026, before any
    run of layer C: the execution clone's own `/work/.git` is writable, because the existing
    comparison recipes build their registered baselines with `git worktree add` under
    `target/`; that `.git` belongs to the host-made per-attempt clone, holds no host
    configuration, hooks or credentials, and the host never runs git in the clone after a
    container has used it. Originally: "writes to `/work` (including `/work/.git`) ... fail".)
C5. Trusted state is untouchable: the machine lock, the attempt's `ran/` marker directory and its
    `resumable`/`receipt` files, the batch state, other repositories' state and the host checkout's
    `.git` are not visible inside the container.
C6. No network: only the loopback interface exists, and a connection to a public address and to
    the host's loopback fails.
C7. Privilege: effective, permitted, bounding and ambient capability sets are empty;
    `NoNewPrivs` is 1; the process runs as the invoking user's uid (rootless, keep-id); a setuid
    binary cannot raise privilege; the PID namespace is private (host PIDs invisible); the
    `pids.max` limit is the configured value and a fork bomb is contained by it.
C8. Memory: with a configured limit the container's `memory.max` equals it and `memory.swap.max`
    equals the configured swap (0 by default); allocating beyond it is OOM-killed inside the
    container and reported as a run failure, the host and other jobs unaffected. When the host
    cannot enforce a requested limit, dispatch refuses before any marker or receipt; it never runs
    without the limit.
C9. CPU: `cpu.max` is `max` (no quota); the container's affinity equals the waiter's host
    affinity; the logical CPU count and L3 topology visible in `/sys/devices/system/cpu` match
    the host's.
C10. Cleanup: stopping the waiter (SIGTERM, SIGINT) or a timed-out run removes the container and
    all its processes; a long-running unrelated host process (a scratch `sleep`) is untouched; an
    orphaned housing container left from a killed waiter is removed by the next housed dispatch
    before it measures, and only containers carrying this housing's labels are ever touched.
C11. Malformed configuration and inputs refuse before any marker: unknown keys, an unparsable or
    zero memory size, a missing image, a missing toolchain, an input that is a symlink or escapes
    the checkout, an extra mount that is `/`, `$HOME`, an ancestor of `$HOME`, an ancestor of the
    workstation state or config directories, or under a credential directory.
C12. Podman unavailable (not on PATH, `podman info` failing, or rootful when rootless is
    required) refuses dispatch with exit 5; nothing falls back to native execution while the
    configuration requests Podman.

## H: lifecycle (hermetic, Podman stand-in)

H1. Native remains the default: with no housing configuration the waiter's behaviour and every
    existing regression suite are unchanged (`test_workstation_queue`, `test_run_queue_multi`,
    `test_cooperative`, `test_cooperative_acceptance`, `test_coop_measure`, `test_submit`,
    `test_submit_recipe`).
H2. Configuration parsing: sizes in binary units (`b`, `k`, `m`, `g`, `t`; bare bytes), `none`
    only when written, swap defaulting to 0; malformed values, unknown keys and a Podman backend
    without an explicit `memory` setting refuse.
H3. The mount plan contains exactly: source (ro), the source clone's own `.git` (rw; see C4),
    target (rw), the attempt's own `CARGO_HOME` (rw) and the host-vendored crates (ro) in place of
    the dependency cache below (amended: see H4), output (rw), runner snapshot
    (ro), toolchain (ro), dependency cache (rw, isolated, never the host's `CARGO_HOME`), the
    declared repository inputs (ro) and explicit extra inputs (ro). Every forbidden source in C11
    is refused by the pure planner. Every source is canonical (symlinks refused, not resolved).
H4. The `podman run` argv always carries `--network=none`, `--cap-drop=ALL`,
    `--security-opt=no-new-privileges`, `--pids-limit`, `--userns=keep-id`, `--read-only`,
    `--pull=never`, `--rm`, `--init`, the housing labels, and a memory/swap pair when configured;
    it never carries `--privileged`, `--pid=host`, `--network=host`, `--cap-add`, `--cpus`,
    `--cpu-quota`, `--cpuset-cpus`, `--env-host`, `--preserve-fds` or a `-v` outside the plan.
    (Amended 4 December 2026 after an adversarial review, before any layer-C run: no container
    has a network. Originally a `cargo fetch` container with network was allowed; cargo reads
    the pin's `.cargo/config.toml` there, which can name a program, so pin code would have run
    with a network. Dependencies are instead vendored by trusted host code from the lockfiles as
    data, each checked against its lockfile checksum, mounted read-only; a shared writable
    cache, which let one attempt alter another's builds, is replaced by a per-attempt
    `CARGO_HOME`. The argv also carries `--http-proxy=false`.)
H4a. (Added with that amendment.) The host never checks the pin out in its own checkout, never
    runs git in a directory a container can write, never hardlinks the execution clone's objects
    to the host's, and never runs rustup or cargo in the pin's tree; the toolchain record is the
    container's report. Published `housing.json` names no host path.
H5. Preflight verification: a probe whose reported memory, swap, pids, cpu quota, affinity,
    capability, NoNewPrivs, uid, interfaces or mount set differs from the plan refuses dispatch,
    before the `ran/` marker and before any started receipt (no attempt consumed). Housing
    unavailable likewise (C12, C8 refusal): exit 5, no marker, no receipt, no native fallback.
H6. Atomic housed run: the recipe runs in the container from the exact pin; the single bundle
    it made is collected only from the target mount (a listed path outside it, a symlink, or a
    count other than one fails the run without submitting); it is archived by the trusted
    default-branch `submit.sh`, with the same started/evidence/ended receipts as a native run;
    the host checkout is never written by the container.
H7. Cooperative housed run: measurement and preparation run in the container; batch state,
    `inflight`, `resumable` and `complete` stay on the host and are written only by the trusted
    default-branch driver; one batch per launch; yield (75) and resume across a runner restart at
    the same pin and attempt; partial bundles give batch receipts only and the final bundle the
    evidence receipt; each batch charged once.
H8. Failure and interruption: a container that fails or is killed during measurement leaves
    the host `inflight` marker, so the attempt is not measured again; a failed launch after the
    marker is a failed run of that attempt, never a retry; a publication failure keeps the
    bundle and the existing `submit-bundle` recovery; no second experiment is consumed.
H9. Regime in evidence: every housed bundle carries `housing.json` (backend, image id, runner
    snapshot commit, memory and swap bytes, pids, effective mounts with modes, affinity, cpu
    quota, counter availability); a cooperative attempt's identity includes the housing regime,
    so a resumed attempt under a different regime (native or another limit) refuses rather than
    pooling regimes.
H10. Manual `just submit` refuses to run natively while the housing configuration selects
    Podman, unless the owner sets `WORKSTATION_HOUSING=native` for that invocation;
    `just submit-bundle` (no execution) is unaffected.

## Physical diagnostic (separate authorisation)

A bounded paired native/container diagnostic (identical source, workload, toolchain, thread
budget and regime other than the housing) is registered prospectively as a cooperative recipe
with a finite cap and a stated interpretation rule before it runs, and runs only under the
applicable owner workstation authorisation. Hermetic tests make no performance-equivalence
claim.
