"""Rootless Podman housing for workstation experiments: the trusted host side.

The workstation queue's trusted code (run-queue.sh, await-submit.sh, receipts, submission, the
cooperative driver) stays on the host and comes from origin's default branch. Everything the
exact pin brings (its Justfile recipes, build scripts, benchmarks and measurement procedure)
runs inside a rootless Podman container that sees only what this file mounts:

    /work         the exact pin, a clean clone the host made     read-only
    /work/.git    that clone's own repository (worktrees)        writable
    /work/target  the attempt's build and bundle directory       writable
    /out          the launch's output (results, bundle list)     writable
    /runner       the trusted default-branch runner snapshot     read-only
    /opt/rust     the one Rust toolchain the pin names           read-only
    /cargo        the attempt's own CARGO_HOME (never the host's) writable
    /vendor       crates the host vendored from the pin's lockfiles read-only
    /work/<input> declared repository inputs (corpora)           read-only
    /inputs/<n>   explicit extra inputs the owner configured     read-only

No home directory, workstation state, lock, receipt, credential, socket or other checkout is
mounted. No container ever has a network: the pin's registry dependencies are downloaded by this
file on the host, from the pin's Cargo.lock files as data, each checked against its lockfile
checksum, before any of the pin's code runs. The experiment container has no capabilities,
no-new-privileges, a PID limit, the owner's memory limit (verified in the container's own
cgroup, or dispatch refuses) and no CPU quota or placement. The host never checks the pin out in
its own checkout, never runs git in a directory the container can write, and never runs a tool
(rustup, cargo) that would read the pin's configuration. Configuration, units and the deployment procedure:
bench/podman/README.md. Frozen acceptance tests: bench/podman/ACCEPTANCE.md.

    python3 housing.py mode
    python3 housing.py prepare --repo DIR --recipe R --pin SHA --runner DIR --staging DIR
    python3 housing.py run --staging DIR [--timeout S] [--env K=V]... -- ARGV...
    python3 housing.py collect --staging DIR
    python3 housing.py cleanup --staging DIR
    python3 housing.py orphans

Exit status: 0 done; 2 malformed configuration or arguments; 5 refused (housing unavailable or
unverifiable: nothing was run); `run` passes the command's own status through, 124 on timeout,
125 when Podman could not start the container.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import time
import urllib.request
import uuid
import io

WORK, TARGET, OUT, RUNNER, TOOLCHAIN, CARGO, VENDOR, INPUTS = (
    "/work",
    "/work/target",
    "/out",
    "/runner",
    "/opt/rust",
    "/cargo",
    "/vendor",
    "/inputs",
)
KEYS = {"backend", "memory", "swap", "pids", "image", "toolchain", "inputs", "extra"}
LABEL = "mibz2.housing"
CONTAINER_PATH = f"{TOOLCHAIN}/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
# A container's environment is exactly this, plus what a call names (never the host's).
BASE_ENV = {
    "HOME": "/tmp",
    "PATH": CONTAINER_PATH,
    "CARGO_HOME": CARGO,
    "RUSTUP_AUTO_INSTALL": "0",
    "PYTHONDONTWRITEBYTECODE": "1",
    "LANG": "C.UTF-8",
    "TZ": "UTC",
    "WORKSTATION_HOUSED": "1",
    "CARGO_NET_OFFLINE": "true",
}
# What Podman or the image may add to that environment; anything else refuses dispatch.
ENV_ALLOWED_EXTRA = {"HOSTNAME", "container", "TERM", "PWD", "SHLVL", "_"}
SECRETISH = re.compile(
    r"TOKEN|SECRET|PASSW|CREDENTIAL|SSH_AUTH|^GH_|^GITHUB_|^AWS_|DBUS|XDG_RUNTIME|^SUDO_"
)
# Mount points a rootless container has of its own: pseudo-filesystems and tmpfs under these
# prefixes, and Podman's generated or device files; anything else must be in the plan.
STANDARD_MOUNTS = ("/proc", "/dev", "/sys", "/tmp", "/var/tmp", "/run")
PSEUDO_FS = {"proc", "sysfs", "tmpfs", "devpts", "mqueue", "cgroup", "cgroup2", "devtmpfs", "shm"}
STANDARD_FILES = {
    "/etc/hosts",
    "/etc/hostname",
    "/etc/resolv.conf",
    "/etc/passwd",
    "/etc/group",
    "/run/.containerenv",
    "/run/podman-init",
    "/dev/init",
    "/dev/null",
    "/dev/zero",
    "/dev/full",
    "/dev/tty",
    "/dev/random",
    "/dev/urandom",
    "/dev/console",
}
CRATES_URL = "https://static.crates.io/crates/{name}/{name}-{version}.crate"
REGISTRIES = (
    "registry+https://github.com/rust-lang/crates.io-index",
    "sparse+https://index.crates.io/",
)
# git, with neither the owner's global or system configuration nor any hooks: the host's own
# git operations on the pin's objects run no configured program
GIT_ENV = {"GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1", "GIT_TERMINAL_PROMPT": "0"}
GIT = ["git", "-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false"]
CREDENTIAL_DIRS = (
    ".ssh",
    ".gnupg",
    ".config/gh",
    ".git-credentials",
    ".docker",
    ".netrc",
    ".local/share/containers",
    ".config/containers",
    ".password-store",
    ".aws",
    ".kube",
    ".cargo/credentials",
    ".cargo/credentials.toml",
    ".pypirc",
)
SYSTEM_DIRS = ("/proc", "/sys", "/dev", "/run", "/var/run", "/etc", "/boot", "/root")
MiB = 1 << 20


class Refusal(Exception):
    """Housing cannot be established as configured: nothing may run (exit 5)."""


class Malformed(Exception):
    """The configuration or an argument is malformed (exit 2)."""


# ---------------------------------------------------------------- configuration


def xdg(env, key, default):
    v = env.get(key, "")
    return Path(v) if v.startswith("/") else Path(env["HOME"]) / default


def config_file(env):
    return xdg(env, "XDG_CONFIG_HOME", ".config") / "workstation" / "housing"


def parse_size(text, what):
    """Bytes from `<N>[b|k|m|g|t]` (binary units: 1g = 1024^3 bytes); zero is refused."""
    m = re.fullmatch(r"([0-9]+)([bkmgt]?)", text.strip().lower())
    if not m:
        raise Malformed(f"{what} {text!r} is not <integer>[b|k|m|g|t] (binary units)")
    n = int(m.group(1)) << {"": 0, "b": 0, "k": 10, "m": 20, "g": 30, "t": 40}[m.group(2)]
    if n <= 0:
        raise Malformed(f"{what} {text!r} must be positive (write `none` for no limit)")
    return n


def load_config(env):
    """The housing configuration: the owner's file, then WORKSTATION_HOUSING* overrides."""
    raw, extra = {}, []
    path = config_file(env)
    if path.exists():
        for n, line in enumerate(path.read_text().splitlines(), 1):
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            key, sep, value = (s.strip() for s in line.partition("="))
            if not sep or key not in KEYS or not value:
                raise Malformed(
                    f"{path}:{n}: expected one of {sorted(KEYS)} = <value>, got {line!r}"
                )
            if key == "extra":
                extra.append(value)
            elif key in raw:
                raise Malformed(f"{path}:{n}: {key} is set twice")
            else:
                raw[key] = value
    for key, var in (
        ("backend", "WORKSTATION_HOUSING"),
        ("memory", "WORKSTATION_HOUSING_MEM"),
        ("swap", "WORKSTATION_HOUSING_SWAP"),
    ):
        if env.get(var):
            raw[key] = env[var]
    cfg = {"backend": raw.get("backend", "native"), "file": str(path)}
    if cfg["backend"] not in ("native", "podman"):
        raise Malformed(f"backend {cfg['backend']!r} is neither native nor podman")
    if cfg["backend"] == "native":
        return cfg
    if "memory" not in raw:
        raise Malformed(
            "the podman backend needs an explicit memory setting (memory = <size>, or memory = none "
            f"to run without a limit) in {path} or WORKSTATION_HOUSING_MEM; there is no default"
        )
    cfg["memory"] = None if raw["memory"] == "none" else parse_size(raw["memory"], "memory")
    swap = raw.get("swap", "0")
    if cfg["memory"] is None:
        if swap != "0":
            raise Malformed("swap needs a memory limit")
        cfg["swap"] = None
    else:
        cfg["swap"] = 0 if swap == "0" else parse_size(swap, "swap")
    pids = raw.get("pids", "4096")
    if not re.fullmatch(r"[0-9]+", pids) or not 64 <= int(pids) <= 1_000_000:
        raise Malformed(f"pids {pids!r} is not a count from 64 to 1000000")
    cfg["pids"] = int(pids)
    cfg["image"] = raw.get("image")
    if cfg["image"] is not None and not re.fullmatch(
        r"[A-Za-z0-9][A-Za-z0-9._/:@-]*", cfg["image"]
    ):
        raise Malformed(f"image {cfg['image']!r} is not an image reference")
    cfg["toolchain"] = raw.get("toolchain")
    inputs = raw.get("inputs", "corpora")
    names = [] if inputs == "none" else [s.strip() for s in inputs.split(",") if s.strip()]
    for name in names:
        if not re.fullmatch(
            r"[A-Za-z0-9_][A-Za-z0-9._-]*(/[A-Za-z0-9_][A-Za-z0-9._-]*)*", name
        ) or name.split("/")[0] in (".git", "target"):
            raise Malformed(f"input {name!r} is not a plain repository-relative directory")
    cfg["inputs"] = names
    for e in extra:
        if not e.startswith("/"):
            raise Malformed(f"extra {e!r} is not an absolute path")
    cfg["extra"] = extra
    return cfg


def default_image(runner):
    """localhost/mibz2-housing:<first 12 hex of the Containerfile's sha256>."""
    data = (Path(runner) / "bench" / "podman" / "Containerfile").read_bytes()
    return f"localhost/mibz2-housing:{hashlib.sha256(data).hexdigest()[:12]}"


# ---------------------------------------------------------------- the mount plan


def _within(path, root):
    return path == root or root in path.parents


def protected_paths(env, repo):
    """What no mount may expose, contain or sit inside of."""
    home = Path(os.path.realpath(env["HOME"]))
    state = Path(os.path.realpath(xdg(env, "XDG_STATE_HOME", ".local/state")))
    config = Path(os.path.realpath(xdg(env, "XDG_CONFIG_HOME", ".config")))
    name = repo_name(repo)
    inside = [
        state / "workstation",
        config / "workstation",
        Path(os.path.realpath(repo)) / ".git",
        state / name / "workstation" / "ran",
        state / name / "workstation" / "logs",
    ]
    inside += [home / c for c in CREDENTIAL_DIRS] + [Path(p) for p in SYSTEM_DIRS]
    runtime = env.get("XDG_RUNTIME_DIR")
    if runtime:
        inside.append(Path(os.path.realpath(runtime)))
    # (ancestors only: the home, state and config roots may hold mounts, but never be one)
    return {"home": home, "state": state, "config": config, "inside": inside}


def check_source(host, prot, kind):
    """A mount source: absolute, existing, canonical, never a protected place or ancestor."""
    p = Path(host)
    if not p.is_absolute():
        raise Refusal(f"{kind} {host}: not an absolute path")
    if any(c in host for c in ":,\n"):
        raise Refusal(f"{kind} {host}: a path with ':', ',' or a newline cannot be mounted safely")
    if os.path.realpath(p) != os.path.normpath(p):
        raise Refusal(
            f"{kind} {host}: not canonical (a symlink, or one in its path); name "
            f"{os.path.realpath(p)} explicitly instead"
        )
    if not p.exists():
        raise Refusal(f"{kind} {host}: does not exist")
    if p == Path("/"):
        raise Refusal(f"{kind} {host}: the host root")
    for root in (prot["home"], prot["state"], prot["config"]):
        if _within(root, p):
            raise Refusal(f"{kind} {host}: contains {root}")
    for place in prot["inside"]:
        if _within(place, p) or _within(p, place):
            raise Refusal(f"{kind} {host}: overlaps protected {place}")
    return p


def repo_name(repo):
    url = subprocess.run(
        ["git", "-C", str(repo), "remote", "get-url", "origin"], capture_output=True, text=True
    ).stdout.strip()
    name = url.rstrip("/").removesuffix(".git").rsplit("/", 1)[-1].rsplit(":", 1)[-1]
    if not re.fullmatch(r"[A-Za-z0-9._-]+", name or ""):
        raise Refusal(f"{repo}: cannot name its origin repository")
    return name


def plan_mounts(cfg, env, *, repo, staging, runner, toolchain, vendor):
    """[(host, target, mode)] for the experiment container, every source checked."""
    prot = protected_paths(env, repo)
    staging = Path(staging)
    plan = [
        (staging / "src", WORK, "ro"),
        (staging / "src" / ".git", f"{WORK}/.git", "rw"),
        (staging / "target", TARGET, "rw"),
        (staging / "out", OUT, "rw"),
        (Path(runner), RUNNER, "ro"),
        (Path(toolchain), TOOLCHAIN, "ro"),
        (staging / "cargo-home", CARGO, "rw"),
        (Path(vendor), VENDOR, "ro"),
    ]
    repo = Path(os.path.realpath(repo))
    for name in cfg["inputs"]:
        host = repo / name
        if host.is_symlink() or not host.exists():
            # (a symlinked input is refused, never followed to its target's parent)
            if host.is_symlink():
                raise Refusal(
                    f"input {name}: {host} is a symlink; configure its target as an extra"
                )
            continue  # an absent input is simply not mounted
        if not host.is_dir():
            raise Refusal(f"input {name}: {host} is not a directory")
        plan.append((host, f"{WORK}/{name}", "ro"))
    seen = set()
    for e in cfg["extra"]:
        base = Path(e).name
        if base in seen or not re.fullmatch(r"[A-Za-z0-9._-]+", base):
            raise Refusal(f"extra {e}: its name {base!r} is unusable or repeated")
        seen.add(base)
        plan.append((Path(e), f"{INPUTS}/{base}", "ro"))
    out, targets = [], set()
    for host, target, mode in plan:
        check_source(str(host), prot, target)
        if target in targets:
            raise Refusal(f"two mounts at {target}")
        targets.add(target)
        out.append((str(host), target, mode))
    return out


def dangling(host_dir):
    """Symlinks inside a read-only input whose targets the container will not see."""
    out = []
    for root, dirs, files in os.walk(host_dir):
        for n in dirs + files:
            p = Path(root, n)
            if p.is_symlink():
                t = Path(os.path.realpath(p))
                if not _within(t, Path(host_dir)):
                    out.append(f"{p} -> {t}")
    return out[:20]


# ---------------------------------------------------------------- podman


def podman(env):
    return env.get("WORKSTATION_PODMAN") or "podman"


def selinux_opt():
    """`z` under an enforcing SELinux (as lmmx/claude-container): shared label, never `Z`."""
    try:
        out = subprocess.run(["getenforce"], capture_output=True, text=True, timeout=10).stdout
    except (OSError, subprocess.SubprocessError):
        return ""
    return ",z" if out.strip() == "Enforcing" else ""


def run_argv(cfg, spec, mounts, *, env, name, role, argv, env_extra=(), workdir=WORK):
    """The one `podman run` command line the housing uses."""
    a = [
        podman(env),
        "run",
        "--rm",
        "--init",
        f"--name={name}",
        f"--label={LABEL}=1",
        f"--label={LABEL}.repo={spec['repo_name']}",
        f"--label={LABEL}.role={role}",
        "--pull=never",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        f"--pids-limit={cfg['pids']}",
        "--userns=keep-id",
        "--read-only",
        "--hostname=housing",
        "--network=none",
        "--http-proxy=false",
        f"--workdir={workdir}",
    ]
    if cfg["memory"] is not None:
        a += [f"--memory={cfg['memory']}", f"--memory-swap={cfg['memory'] + cfg['swap']}"]
    sel = spec.get("selinux", "")
    for host, target, mode in mounts:
        a.append(f"--volume={host}:{target}:{mode}{sel}")
    inner = dict(BASE_ENV)
    for kv in env_extra:
        k, _, v = kv.partition("=")
        inner[k] = v
    for k in sorted(inner):
        a.append(f"--env={k}={inner[k]}")
    return a + [spec["image_id"], *argv]


PROBE = r"""
import ctypes, json, os, struct
def r(p):
    try:
        return open(p).read().strip()
    except OSError:
        return None
st = {}
for line in open("/proc/self/status"):
    k, _, v = line.partition(":")
    st[k] = v.strip()
mounts = []
for line in open("/proc/self/mountinfo"):
    f = line.split()
    fstype = f[f.index("-") + 1]
    mounts.append([f[4].replace("\\040", " "), "ro" if "ro" in f[5].split(",") else "rw", fstype])
def perf(kind, config):
    nr = {"x86_64": 298, "aarch64": 241}.get(os.uname().machine)
    if nr is None:
        return "unknown architecture"
    attr = bytearray(128)
    struct.pack_into("IIQ", attr, 0, kind, 128, config)
    struct.pack_into("Q", attr, 40, (1 << 0) | (1 << 5) | (1 << 6))  # disabled, user only
    libc = ctypes.CDLL(None, use_errno=True)
    fd = libc.syscall(nr, ctypes.c_char_p(bytes(attr)), 0, -1, -1, 0)
    if fd >= 0:
        os.close(fd)
        return "available"
    return os.strerror(ctypes.get_errno())
print(json.dumps({
    "uid": os.getuid(),
    "cap": {k: st.get(k) for k in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb")},
    "no_new_privs": st.get("NoNewPrivs"),
    "memory_max": r("/sys/fs/cgroup/memory.max"),
    "swap_max": r("/sys/fs/cgroup/memory.swap.max"),
    "pids_max": r("/sys/fs/cgroup/pids.max"),
    "cpu_max": r("/sys/fs/cgroup/cpu.max"),
    "affinity": sorted(os.sched_getaffinity(0)),
    "online_cpus": r("/sys/devices/system/cpu/online"),
    "interfaces": sorted(os.listdir("/sys/class/net")),
    "mounts": mounts,
    "env": sorted(os.environ),
    "perf_event_paranoid": r("/proc/sys/kernel/perf_event_paranoid"),
    "counters": {"task-clock": perf(1, 1), "cycles": perf(0, 0)},
    "toolchain": os.path.exists("/opt/rust/bin/cargo"),
}))
"""

ZERO_CAPS = "0000000000000000"


def expected_mem(cfg):
    """memory.max and memory.swap.max as configured; with no limit, unlimited or absent (an
    undelegated memory controller has no files, and no limit either)."""
    if cfg["memory"] is None:
        return ("max", None), ("max", None)
    return (str(cfg["memory"]),), (str(cfg["swap"]),)


def verify_probe(cfg, mounts, probe, host_uid, host_affinity, env_names=()):
    """Every way the container differs from its plan (empty: verified)."""
    bad = []
    mem, swap = expected_mem(cfg)
    if probe.get("memory_max") not in mem:
        bad.append(f"memory.max is {probe.get('memory_max')}, configured {mem[0]}")
    if probe.get("swap_max") not in swap:
        bad.append(f"memory.swap.max is {probe.get('swap_max')}, configured {swap[0]}")
    if probe.get("pids_max") != str(cfg["pids"]):
        bad.append(f"pids.max is {probe.get('pids_max')}, configured {cfg['pids']}")
    cpu = probe.get("cpu_max")
    if cpu is not None and not str(cpu).startswith("max"):  # (absent: no cpu controller, no quota)
        bad.append(f"cpu.max is {cpu}: a CPU quota is set")
    if probe.get("affinity") != host_affinity:
        bad.append(f"affinity {probe.get('affinity')} differs from the host's {host_affinity}")
    caps = probe.get("cap") or {}
    for k in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"):
        if caps.get(k) != ZERO_CAPS:
            bad.append(f"{k} is {caps.get(k)}, not empty")
    if probe.get("no_new_privs") != "1":
        bad.append("no-new-privileges is not set")
    if probe.get("uid") != host_uid:
        bad.append(f"runs as uid {probe.get('uid')}, not the invoking user's {host_uid}")
    if probe.get("interfaces") != ["lo"]:
        bad.append(f"network interfaces {probe.get('interfaces')}, expected only lo")
    allowed = set(BASE_ENV) | set(env_names) | ENV_ALLOWED_EXTRA
    extra = sorted(set(probe.get("env", [])) - allowed)
    if extra:
        bad.append(f"unexpected environment variables: {extra}")
    seen, kinds = {}, {}
    for entry in probe.get("mounts", []):
        mp, mode, fstype = (list(entry) + [None])[:3]
        seen.setdefault(mp, set()).add(mode)
        kinds.setdefault(mp, set()).add(fstype)
    planned = {t: m for _, t, m in mounts}
    for target, mode in planned.items():
        if target not in seen:
            bad.append(f"{target} is not mounted")
        elif mode == "ro" and "rw" in seen[target]:
            bad.append(f"{target} is writable, planned read-only")
        elif mode == "rw" and "rw" not in seen[target]:
            bad.append(f"{target} is read-only, planned writable")
    if "/" in seen and "rw" in seen["/"]:
        bad.append("the container's root filesystem is writable")
    for mp in seen:
        if mp == "/" or mp in planned or mp in STANDARD_FILES:
            continue
        if (
            any(mp == s or mp.startswith(s + "/") for s in STANDARD_MOUNTS)
            and kinds[mp] <= PSEUDO_FS
        ):
            continue
        bad.append(f"unplanned mount {mp} ({', '.join(sorted(map(str, kinds[mp])))})")
    return bad


def podman_facts(env):
    """`podman info` as JSON; Refusal when Podman is missing or broken."""
    try:
        p = subprocess.run(
            [podman(env), "info", "--format", "json"],
            capture_output=True,
            text=True,
            timeout=120,
            env=env,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        raise Refusal(f"podman is unavailable: {exc}") from None
    if p.returncode:
        raise Refusal(f"podman info failed: {p.stderr.strip()[:300]}")
    try:
        return json.loads(p.stdout)
    except ValueError:
        raise Refusal("podman info is not JSON") from None


def check_host(cfg, info):
    host = info.get("host", {})
    if not host.get("security", {}).get("rootless"):
        raise Refusal("podman is not rootless for this user; the housing runs only rootless")
    if host.get("cgroupVersion") != "v2":
        raise Refusal(f"cgroups {host.get('cgroupVersion')}: the housing's limits need cgroups v2")
    controllers = set(host.get("cgroupControllers") or [])
    need = {"pids"} | ({"memory"} if cfg["memory"] is not None else set())
    missing = sorted(need - controllers)
    if missing:
        raise Refusal(
            f"the {', '.join(missing)} cgroup controller(s) are not delegated to this user, so the "
            "requested limits cannot be enforced; nothing was run (README: delegation)"
        )


def read_pin_file(src, rel, limit=1 << 20):
    """A regular file of the exact-pin source, read as data (never a symlink or special file)."""
    p = Path(src) / rel
    if p.is_symlink() or not p.is_file() or p.stat().st_size > limit:
        raise Refusal(f"{rel} at the pin is not a regular file of at most {limit} bytes")
    return p.read_text(errors="replace")


def resolve_toolchain(cfg, env, src):
    """The pin's exact toolchain directory (never installed, never the rustup proxies)."""
    if cfg.get("toolchain"):
        t = Path(cfg["toolchain"])
    else:
        text = read_pin_file(src, "rust-toolchain.toml", 64 << 10)
        m = re.search(r'^\s*channel\s*=\s*"([0-9A-Za-z.\-]+)"\s*$', text, re.M)
        if not m:
            raise Refusal("rust-toolchain.toml names no channel")
        rustup = xdg(env, "RUSTUP_HOME", ".rustup")
        arch = os.uname().machine
        t = rustup / "toolchains" / f"{m.group(1)}-{arch}-unknown-linux-gnu"
    t = Path(os.path.realpath(t))
    if not (t / "bin" / "cargo").is_file() or not (t / "bin" / "rustc").is_file():
        raise Refusal(f"toolchain {t} is not installed (install it on the host with rustup first)")
    return t


def image_id(env, image):
    p = subprocess.run(
        [podman(env), "image", "inspect", "--format", "{{.Id}}", image],
        capture_output=True,
        text=True,
        timeout=120,
        env=env,
    )
    if p.returncode or not re.fullmatch(r"[0-9a-f]{64}", p.stdout.strip()):
        raise Refusal(
            f"image {image} is not built here (owner: just housing-image); nothing pulls it"
        )
    return p.stdout.strip()


def remove_orphans(env):
    """Containers of this housing still present while the machine lock is held are orphans
    (a killed waiter's); only containers carrying the housing's label are touched."""
    try:
        p = subprocess.run(
            [podman(env), "ps", "-a", "-q", f"--filter=label={LABEL}=1"],
            capture_output=True,
            text=True,
            timeout=120,
            env=env,
        )
    except (OSError, subprocess.SubprocessError):
        return []
    ids = p.stdout.split() if p.returncode == 0 else []
    if ids:
        subprocess.run(
            [podman(env), "rm", "-f", "-t", "5", *ids], capture_output=True, timeout=300, env=env
        )
    return ids


# ---------------------------------------------------------------- staging


def git_host(repo, *args, capture=True):
    """git in a host repository the container cannot write, with no configured programs."""
    return subprocess.run(
        [*GIT, "-C", str(repo), *args],
        capture_output=capture,
        text=True,
        env={**os.environ, **GIT_ENV},
        stdin=subprocess.DEVNULL,
    )


def make_source(repo, pin, src, also=()):
    """The exact pin's execution clone, made by the host before any of the pin's code runs.

    Objects are fetched into a fresh repository (never hardlinked, so nothing the container does
    to them can reach the host's): the pin and its whole ancestry, the tags, `origin/bench-data`
    when present, and any registered role pins (`also`), so a recipe can build an ancestral or
    registered baseline with `git worktree add` under target/. No remote, hooks or host
    configuration. The container mounts its working tree read-only and its own .git writable, so
    once a container has run, the host never runs git in it again (a resumed attempt reuses it as
    it is) and reads its working tree only as data."""
    if (src / ".git").is_dir() and not (src / ".git").is_symlink():
        return
    if src.is_symlink():
        src.unlink()
    elif src.exists():
        shutil.rmtree(src)
    refspecs = [pin, "+refs/tags/*:refs/tags/*", *also]
    if (
        git_host(repo, "rev-parse", "-q", "--verify", "refs/remotes/origin/bench-data").returncode
        == 0
    ):
        refspecs.append("+refs/remotes/origin/bench-data:refs/remotes/origin/bench-data")
    for cmd in (
        ["init", "-q", "--template=", str(src)],
        ["-C", str(src), "fetch", "-q", "--no-tags", f"file://{repo}", *refspecs],
        ["-C", str(src), "checkout", "-q", "--detach", pin],
    ):
        p = subprocess.run(
            [*GIT, *cmd],
            capture_output=True,
            text=True,
            env={**os.environ, **GIT_ENV},
            stdin=subprocess.DEVNULL,
        )
        if p.returncode:
            raise Refusal(
                f"could not make the exact-pin source: git {' '.join(cmd[:3])}: {p.stderr.strip()[:200]}"
            )
    head = git_host(src, "rev-parse", "HEAD")
    if head.stdout.strip() != pin:
        raise Refusal(f"{src} is not at {pin}")


def role_pins(repo, pin, recipe):
    """A cooperative registration's role pins (for the clone), read from the pin as data."""
    p = git_host(repo, "show", f"{pin}:bench/cooperative/{recipe}.json")
    if p.returncode:
        return []
    try:
        roles = json.loads(p.stdout).get("roles") or {}
    except (ValueError, AttributeError):
        return []
    shas = [v for v in roles.values() if isinstance(v, str) and re.fullmatch(r"[0-9a-f]{40}", v)]
    return [
        v
        for v in shas
        if v != pin and git_host(repo, "cat-file", "-e", f"{v}^{{commit}}").returncode == 0
    ]


# ---------------------------------------------------------------- dependencies


def lock_packages(src):
    """(registry packages {(name, version): checksum}, unvendorable sources) from every
    Cargo.lock in the exact-pin source, read as data."""
    try:
        import tomllib
    except ImportError:
        raise Refusal("vendoring needs Python 3.11 or later on the host (tomllib)") from None
    pkgs, other = {}, set()
    for root, dirs, files in os.walk(src):
        dirs[:] = [
            d for d in dirs if d not in (".git", "target") and not Path(root, d).is_symlink()
        ]
        if "Cargo.lock" not in files:
            continue
        rel = os.path.relpath(Path(root, "Cargo.lock"), src)
        try:
            lock = tomllib.loads(read_pin_file(src, rel, 16 << 20))
        except tomllib.TOMLDecodeError as exc:
            raise Refusal(f"{rel}: not TOML ({exc})") from None
        for pkg in lock.get("package", []):
            source, name, version = pkg.get("source"), pkg.get("name", ""), pkg.get("version", "")
            if source is None:
                continue  # a path dependency: in the source itself
            if source not in REGISTRIES:
                other.add(f"{rel}: {name} {source.split('#')[0]}")
                continue
            checksum = pkg.get("checksum", "")
            if not (
                re.fullmatch(r"[A-Za-z0-9_-]+", name)
                and re.fullmatch(r"[0-9A-Za-z.+-]+", version)
                and re.fullmatch(r"[0-9a-f]{64}", checksum)
            ):
                raise Refusal(f"{rel}: malformed package entry {name!r} {version!r}")
            if pkgs.setdefault((name, version), checksum) != checksum:
                raise Refusal(f"{name} {version}: two lockfiles give different checksums")
    return pkgs, sorted(other)


def unpack_crate(data, name, version, dest):
    """A .crate's files under dest, refusing anything outside `<name>-<version>/` (regular files
    and directories only; symlinks and devices are left out)."""
    prefix = f"{name}-{version}"
    total = 0
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tf:
        for m in tf.getmembers():
            parts = Path(m.name).parts
            if m.name.startswith("/") or ".." in parts or not parts or parts[0] != prefix:
                raise Refusal(f"{prefix}.crate has an unsafe member {m.name!r}")
            rel = Path(*parts[1:]) if len(parts) > 1 else None
            if rel is None:
                continue
            total += max(m.size, 0)
            if total > 512 * MiB:
                raise Refusal(f"{prefix}.crate unpacks to more than 512 MiB")
            out = dest / rel
            if m.isdir():
                out.mkdir(parents=True, exist_ok=True)
            elif m.isfile():
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_bytes(tf.extractfile(m).read())
                out.chmod(0o755 if m.mode & 0o111 else 0o644)


def vendor(src, store, env):
    """Every registry crate the pin's lockfiles name, in the vendor store (cargo's directory
    source layout), downloaded and checked against its lockfile checksum by this trusted code.
    The store is read-only to every container; nothing of the pin runs here."""
    pkgs, other = lock_packages(src)
    url = env.get("WORKSTATION_HOUSING_CRATES") or CRATES_URL
    fetched = 0
    for (name, version), checksum in sorted(pkgs.items()):
        dest = store / f"{name}-{version}"
        marker = dest / ".cargo-checksum.json"
        if marker.is_file() and json.loads(marker.read_text()).get("package") == checksum:
            continue
        try:
            with urllib.request.urlopen(url.format(name=name, version=version), timeout=120) as r:
                data = r.read(64 * MiB + 1)
        except OSError as exc:
            raise Refusal(f"could not download {name} {version}: {exc}") from None
        if len(data) > 64 * MiB or hashlib.sha256(data).hexdigest() != checksum:
            raise Refusal(f"{name} {version}: the download does not match its lockfile checksum")
        tmp = store / f".{name}-{version}.{uuid.uuid4().hex[:8]}"
        tmp.mkdir(parents=True)
        try:
            unpack_crate(data, name, version, tmp)
            (tmp / ".cargo-checksum.json").write_text(
                json.dumps({"files": {}, "package": checksum})
            )
            if dest.exists():
                shutil.rmtree(dest)
            tmp.rename(dest)
        finally:
            if tmp.exists():
                shutil.rmtree(tmp)
        fetched += 1
    return {"crates": len(pkgs), "downloaded": fetched, "unvendored": other}


CARGO_CONFIG = f"""# written by bench/podman/housing.py: offline, from the host-vendored crates only
[source.crates-io]
replace-with = "housing-vendor"

[source.housing-vendor]
directory = "{VENDOR}"

[net]
offline = true
"""


def write_cargo_home(home):
    """The attempt's CARGO_HOME with only the housing's config (rewritten at each launch: the
    container may have changed it, never a later attempt's)."""
    home.mkdir(exist_ok=True)
    cfg = home / "config.toml"
    if cfg.is_symlink() or cfg.exists():
        if cfg.is_dir() and not cfg.is_symlink():
            shutil.rmtree(cfg)
        else:
            cfg.unlink()
    fd = os.open(cfg, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o644)
    with os.fdopen(fd, "w") as f:
        f.write(CARGO_CONFIG)


def reset_dir(d):
    """Empty a container-written directory (never following its symlinks)."""
    if d.is_symlink():
        d.unlink()
    elif d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)


def prepare(args, env):
    cfg = load_config(env)
    if cfg["backend"] != "podman":
        raise Malformed("prepare is only for the podman backend")
    repo = Path(os.path.realpath(args.repo))
    staging = Path(os.path.realpath(args.staging))
    if not re.fullmatch(r"[0-9a-f]{40}", args.pin):
        raise Malformed("pin is not a full commit id")
    info = podman_facts(env)
    check_host(cfg, info)
    runner = Path(os.path.realpath(args.runner))
    image = cfg["image"] or default_image(runner)
    spec = {
        "repo": str(repo),
        "repo_name": repo_name(repo),
        "recipe": args.recipe,
        "pin": args.pin,
        "staging": str(staging),
        "image": image,
        "image_id": image_id(env, image),
        "selinux": selinux_opt(),
        "config": {k: v for k, v in cfg.items() if k != "file"},
        "podman_version": info.get("version", {}).get("Version"),
        "runner": str(runner),
        "runner_commit": args.runner_commit,
    }
    store = (
        xdg(env, "XDG_CACHE_HOME", ".cache")
        / spec["repo_name"]
        / "workstation"
        / "housing"
        / "vendor"
    )
    staging.mkdir(parents=True, exist_ok=True)
    store.mkdir(parents=True, exist_ok=True)
    make_source(repo, args.pin, staging / "src", role_pins(repo, args.pin, args.recipe))
    toolchain = resolve_toolchain(cfg, env, staging / "src")
    for d in ("target", "out"):
        (staging / d).mkdir(exist_ok=True)
    # Dependencies, before any of the pin's code runs: trusted code, lockfiles as data.
    spec["vendor"] = vendor(staging / "src", Path(os.path.realpath(store)), env)
    write_cargo_home(staging / "cargo-home")
    for name in cfg["inputs"]:  # mount points inside the read-only source
        (staging / "src" / name).mkdir(parents=True, exist_ok=True)
    (staging / "src" / "target").mkdir(exist_ok=True)
    mounts = plan_mounts(
        cfg,
        env,
        repo=repo,
        staging=staging,
        runner=runner,
        toolchain=toolchain,
        vendor=Path(os.path.realpath(store)),
    )
    spec["mounts"] = mounts
    spec["dangling"] = {
        t: dangling(h) for h, t, m in mounts if t.startswith(WORK + "/") and m == "ro"
    }
    removed = remove_orphans(env)
    if removed:
        print(f"housing: removed {len(removed)} orphaned housing container(s): {' '.join(removed)}")
    argv = run_argv(
        cfg,
        spec,
        mounts,
        name=f"housing-probe-{uuid.uuid4().hex[:12]}",
        role="probe",
        argv=["python3", "-I", "-c", PROBE],
        env=env,
    )
    p = subprocess.run(
        argv, capture_output=True, text=True, timeout=300, env=env, stdin=subprocess.DEVNULL
    )
    if p.returncode:
        raise Refusal(f"the probe container did not run: {(p.stderr or p.stdout).strip()[-400:]}")
    try:
        probe = json.loads(p.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        raise Refusal("the probe container reported nothing readable") from None
    bad = verify_probe(cfg, mounts, probe, os.getuid(), sorted(os.sched_getaffinity(0)))
    if not probe.get("toolchain"):
        bad.append("the toolchain is not usable at /opt/rust")
    if bad:
        raise Refusal("the container differs from its plan: " + "; ".join(bad))
    spec["regime"] = regime(spec, probe)
    tmp = staging / "spec.json.tmp"
    tmp.write_text(json.dumps(spec, indent=1, sort_keys=True))
    tmp.replace(staging / "spec.json")
    print(
        f"housing: podman {spec['podman_version']}, image {image} ({spec['image_id'][:12]}), "
        f"memory {fmt(cfg['memory'])} + swap {fmt(cfg['swap'])}, pids {cfg['pids']}, network none"
    )
    for host, target, mode in mounts:
        print(f"housing:   {target:<14} {mode}  {host}")
    for target, links in spec["dangling"].items():
        for link in links:
            print(f"housing: warning: {target}: {link} (its target is not mounted)")
    v = spec["vendor"]
    print(f"housing: {v['crates']} registry crates vendored ({v['downloaded']} downloaded now)")
    for o in v["unvendored"]:
        print(f"housing: warning: not vendored (builds needing it fail offline): {o}")
    return 0


def fmt(n):
    if n is None:
        return "unlimited"
    for unit, shift in (("t", 40), ("g", 30), ("m", 20), ("k", 10)):
        if n >= 1 << shift and n % (1 << shift) == 0:
            return f"{n >> shift}{unit}"
    return f"{n}b"


def regime(spec, probe):
    """What evidence records about the housing (housing.json); `identity` is the part a
    resumed cooperative attempt must match exactly."""
    cfg = spec["config"]
    identity = {
        "backend": "podman",
        "image_id": spec["image_id"],
        "memory_bytes": cfg["memory"],
        "swap_bytes": cfg["swap"],
        "pids": cfg["pids"],
        "mounts": [[t, m] for _, t, m in spec["mounts"]],
    }
    return {
        "identity": identity,
        "image": spec["image"],
        "podman_version": spec["podman_version"],
        "runner_commit": spec.get("runner_commit"),
        "cpu_max": probe.get("cpu_max"),
        "affinity": probe.get("affinity"),
        "online_cpus": probe.get("online_cpus"),
        "perf_event_paranoid": probe.get("perf_event_paranoid"),
        "counters": probe.get("counters"),
        "network": "none",
        "memory_max": probe.get("memory_max"),
        "swap_max": probe.get("swap_max"),
    }


def load_spec(staging):
    """The prepared spec; its `staging` is the canonical path every later step uses."""
    path = Path(os.path.realpath(staging)) / "spec.json"
    if not path.is_file():
        raise Refusal(f"{path}: the housing was not prepared")
    return json.loads(path.read_text())


# ---------------------------------------------------------------- run


def run(staging, argv, env, *, timeout=None, env_extra=(), keep_out=False):
    """Run ARGV in the experiment container; the command's status, 124 on timeout, 125 when
    podman could not start it. Interrupting this process removes the container."""
    spec = load_spec(staging)
    staging = Path(spec["staging"])
    cfg = spec["config"]
    write_cargo_home(staging / "cargo-home")
    if not keep_out:
        reset_dir(staging / "out")
    name = f"housing-{spec['repo_name']}-{uuid.uuid4().hex[:12]}"
    a = run_argv(
        cfg, spec, spec["mounts"], name=name, role="run", argv=argv, env_extra=env_extra, env=env
    )
    kill = lambda: subprocess.run(
        [podman(env), "rm", "-f", "-t", "5", name],  # noqa: E731
        capture_output=True,
        timeout=300,
        env=env,
    )
    stopped = []

    def stop(signum, _frame):
        # (the container goes; the interrupted wait below then returns: never wait in here)
        stopped.append(signum)
        kill()

    old = {s: signal.signal(s, stop) for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP)}
    try:
        proc = subprocess.Popen(a, env=env, stdin=subprocess.DEVNULL)
        try:
            rc = proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            kill()
            proc.wait()
            print(
                f"housing: {' '.join(argv[:3])} timed out after {timeout} s; container removed",
                file=sys.stderr,
            )
            return 124
    finally:
        for s, h in old.items():
            signal.signal(s, h)
    if stopped:
        print(f"housing: interrupted (signal {stopped[0]}); container removed", file=sys.stderr)
        return 128 + stopped[0]
    return rc


# ---------------------------------------------------------------- collect


def collect(staging, *, before=None):
    """The single bundle the recipe made, from the target mount only, repacked by the host with
    housing.json; its host path. Refusal (exit 1) for anything but exactly one safe bundle."""
    spec = load_spec(staging)
    staging = Path(spec["staging"])
    target = staging / "target"
    listed = []
    lst = staging / "out" / "submit-bundles"
    if lst.is_file() and not lst.is_symlink():
        for line in lst.read_text(errors="replace").splitlines()[:100]:
            line = line.strip()
            if not line:
                continue
            if not line.startswith(TARGET + "/"):
                raise Refusal(f"the recipe listed a bundle outside {TARGET}: {line!r}")
            listed.append(target / line[len(TARGET) + 1 :])
    if not listed:  # a recipe that never ran bundle.sh: the new target/*/*.tar.gz, as just submit
        old = set(before or [])
        listed = [p for p in sorted(target.glob("*/*.tar.gz")) if str(p) not in old]
    listed = sorted(set(listed))
    if len(listed) != 1:
        raise Refusal(f"the recipe made {len(listed)} bundles, not one")
    bundle = listed[0]
    if (
        bundle.is_symlink()
        or not bundle.is_file()
        or os.path.realpath(bundle) != str(bundle)
        or bundle.parent.parent != target
    ):
        raise Refusal(f"{bundle} is not a regular file directly under target/<dir>/")
    if not re.fullmatch(r"[A-Za-z0-9._-]+", bundle.parent.name) or not re.fullmatch(
        r"[A-Za-z0-9._-]+\.tar\.gz", bundle.name
    ):
        raise Refusal(f"{bundle}: cannot name a run from it")
    if bundle.stat().st_size > 95 * MiB:
        raise Refusal(f"{bundle} is over 95 MB")
    stamp = bundle.name[: -len(".tar.gz")]
    original = hashlib.sha256(bundle.read_bytes()).hexdigest()
    dest = staging / "bundles" / bundle.parent.name / bundle.name
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".tmp")
    total = 0
    with tarfile.open(bundle, "r:gz") as src, tarfile.open(tmp, "w:gz") as out:
        for m in src.getmembers():
            parts = Path(m.name).parts
            if m.name.startswith("/") or ".." in parts or not parts or parts[0] != stamp:
                raise Refusal(f"unsafe bundle member {m.name!r}")
            if not (m.isfile() or m.isdir()):
                continue  # (bundle.sh packs regular files only)
            m.name = Path(*parts).as_posix()  # (normalised: `stamp/./x` is `stamp/x`)
            if m.name == f"{stamp}/housing.json":
                raise Refusal("the recipe wrote its own housing.json")
            total += max(m.size, 0)
            if total > 1024 * MiB:
                raise Refusal(f"{bundle} unpacks to more than 1 GiB")
            out.addfile(m, src.extractfile(m) if m.isfile() else None)
        data = json.dumps(
            {
                **spec["regime"],
                "container_bundle_sha256": original,
                "recipe": spec["recipe"],
                "pin": spec["pin"],
            },
            indent=1,
            sort_keys=True,
        ).encode()
        info = tarfile.TarInfo(f"{stamp}/housing.json")
        info.size, info.mtime, info.mode = len(data), int(time.time()), 0o644
        out.addfile(info, io.BytesIO(data))
    tmp.replace(dest)
    return dest


def cleanup(staging):
    """After an attempt ends: drop the source, build tree and output; keep collected bundles,
    the spec and regime (for a submit-bundle retry and inspection)."""
    staging = Path(load_spec(staging)["staging"])
    for d in ("src", "target", "out", "cargo-home"):
        p = staging / d
        if p.is_symlink():
            p.unlink()
        elif p.exists():
            shutil.rmtree(p, ignore_errors=True)


# ---------------------------------------------------------------- cooperative (host side)


class Housed:
    """The cooperative driver's link to its container (bench/cooperative.py, housed mode):
    preparation and measurement run inside it; batch state and markers stay on the host."""

    def __init__(self, staging, env=None):
        self.spec = load_spec(staging)
        self.staging = Path(self.spec["staging"])
        self.env = dict(env or os.environ)
        self.repo = self.spec["repo"]  # the trusted host checkout: git and submission run there
        self.src = self.staging / "src"  # the exact pin, read here only as data

    def regime_identity(self):
        return self.spec["regime"]["identity"]

    def regime(self):
        return self.spec["regime"]

    def _inner(self, verb, plan_path, plan_digest, *rest, timeout=None):
        out = self.staging / "out"
        result = f"{verb}.json"
        argv = [
            "python3",
            "-I",
            f"{RUNNER}/bench/podman/coop_inner.py",
            verb,
            f"{WORK}/{plan_path}",
            plan_digest,
            f"{OUT}/{result}",
            *map(str, rest),
        ]
        rc = run(self.staging, argv, self.env, timeout=timeout)
        if rc:
            raise ValueError(f"housed {verb} failed with status {rc}")
        path = out / result
        if path.is_symlink() or not path.is_file() or path.stat().st_size > 64 * MiB:
            raise ValueError(f"housed {verb} returned no result")
        try:
            return json.loads(path.read_text())
        except ValueError:
            raise ValueError(f"housed {verb} returned malformed JSON") from None

    def facts(self, plan_path, plan_digest):
        self._facts = self._inner("facts", plan_path, plan_digest, timeout=600)
        return self._facts

    def toolchain_record(self):
        """bundle.sh's toolchain.txt, as the container's toolchain reported itself."""
        text = str(getattr(self, "_facts", {}).get("toolchain") or "toolchain: not reported\n")
        return text[:8192] + f"housing toolchain mount: {TOOLCHAIN}\n"

    def prepare(self, plan_path, plan_digest, timeout=3600):
        return self._inner("prepare", plan_path, plan_digest, timeout=timeout)

    def measure(self, plan_path, plan_digest, index, remaining):
        out = self._inner(
            "measure", plan_path, plan_digest, index, remaining, timeout=max(1, int(remaining)) + 60
        )
        if not isinstance(out, dict) or not isinstance(out.get("samples"), list):
            raise ValueError("housed measure returned no samples")
        return out["samples"], out.get("machine")


# ---------------------------------------------------------------- CLI


def main(argv=None):
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("mode")
    sub.add_parser("image", help="the default image tag for this checkout's Containerfile")
    p = sub.add_parser("prepare")
    for k in ("--repo", "--recipe", "--pin", "--runner", "--staging"):
        p.add_argument(k, required=True)
    p.add_argument("--runner-commit", default=None)
    r = sub.add_parser("run")
    r.add_argument("--staging", required=True)
    r.add_argument("--timeout", type=int, default=None)
    r.add_argument("--env", action="append", default=[])
    r.add_argument("argv", nargs=argparse.REMAINDER)
    c = sub.add_parser("collect")
    c.add_argument("--staging", required=True)
    c.add_argument(
        "--before", default=None, help="a file listing target bundles present before the run"
    )
    k = sub.add_parser("cleanup")
    k.add_argument("--staging", required=True)
    sub.add_parser("orphans", help="remove leftover housing containers (machine lock held)")
    args = ap.parse_args(argv)
    env = dict(os.environ)
    try:
        if args.cmd == "mode":
            print(load_config(env)["backend"])
            return 0
        if args.cmd == "image":
            print(default_image(Path(__file__).resolve().parents[2]))
            return 0
        if args.cmd == "prepare":
            return prepare(args, env)
        if args.cmd == "run":
            cmd = args.argv[1:] if args.argv[:1] == ["--"] else args.argv
            if not cmd:
                raise Malformed("run needs a command after --")
            for kv in args.env:
                if not re.fullmatch(r"[A-Z_][A-Z0-9_]*=[^\n]*", kv) or SECRETISH.search(
                    kv.split("=")[0]
                ):
                    raise Malformed(f"--env {kv!r} is not an allowed NAME=value")
            return run(args.staging, cmd, env, timeout=args.timeout, env_extra=args.env)
        if args.cmd == "collect":
            before = Path(args.before).read_text().split() if args.before else None
            print(collect(args.staging, before=before))
            return 0
        if args.cmd == "cleanup":
            cleanup(args.staging)
            return 0
        if args.cmd == "orphans":
            removed = remove_orphans(env)
            if removed:
                print(f"housing: removed {len(removed)} orphaned housing container(s)")
            return 0
    except Malformed as exc:
        print(f"housing: malformed: {exc}", file=sys.stderr)
        return 2
    except Refusal as exc:
        print(f"housing: refused: {exc}", file=sys.stderr)
        return 5 if args.cmd != "collect" else 1
    return 2


if __name__ == "__main__":
    sys.exit(main())
