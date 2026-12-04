"""The Podman housing, hermetically (bench/podman/ACCEPTANCE.md, layer H).

The real runner, waiter, cooperative driver, bundling, submission and receipts run against a
scratch origin; Podman is bench/podman/fake_podman.py, which records every command line, refuses
flags outside the housing's vocabulary and runs the command natively with container paths
rewritten. This proves configuration, planning, wiring and lifecycle. It proves no containment:
that is layer C (bench/test_podman_containment.py), on a host with rootless Podman.

    python3 bench/test_podman_housing.py
"""

import importlib.util
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import hashlib
import io
import tarfile
import tempfile
import time
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SCRIPTS = (
    "run-queue.sh",
    "await-submit.sh",
    "submit.sh",
    "bundle.sh",
    "receipt.sh",
    "cooperative.py",
)
PODMAN_FILES = ("housing.py", "coop_inner.py", "Containerfile", "fake_podman.py")
ATOMIC, COOP = "bench-housed", "bench-housed-coop"


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


housing = load("housing_under_test", HERE / "podman" / "housing.py")


def git(cwd, *args, env=None):
    return subprocess.run(
        ["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True
    ).stdout.strip()


# The pin's atomic recipe, as `just bench-housed` runs it (the fake just runs recipes/<name>.sh).
RECIPE = r"""set -eu
d=target/bench-housed/20261204T000000Z
mkdir -p "$d"
echo "VALID PASS" > "$d/outcome.txt"
echo "vendor=$(grep -c housing-vendor "$CARGO_HOME/config.toml")" > "$d/cargo.txt"
{ echo "housed=${WORKSTATION_HOUSED:-}"; echo "token=${GH_TOKEN:-absent}"; echo "home=$HOME";
  echo "offline=${CARGO_NET_OFFLINE:-}"; echo "cargo_home=${CARGO_HOME:-}"; } > "$d/env.txt"
echo "${1:-noarg}" > "$d/arg.txt"
bash bench/bundle.sh "$d"
"""
FAKE_JUST = """#!/usr/bin/env bash
r=$1; shift
exec bash "recipes/$r.sh" "$@"
"""
STUB = """#!/usr/bin/env bash
echo "{name} 1.99.1 (stub)"
"""
# The host's own rustc, cargo and rustup: under the housing nothing on the host may run them
# (they would read the pin's toolchain file), so each leaves a mark if it ever runs.
HOST_TOOL = """#!/usr/bin/env bash
echo "$0 $*" >> "{mark}"
echo "host {name} (must not run under the housing)"
"""


def crate(name, version, files):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tf:
        for rel, text in files.items():
            data = text.encode()
            info = tarfile.TarInfo(f"{name}-{version}/{rel}")
            info.size = len(data)
            tf.addfile(info, io.BytesIO(data))
    return buf.getvalue()


MEASURE = r"""
import json, os

def measure_batch(plan, index, remaining_seconds):
    with open(os.environ["ACCEPT_LOG"], "a") as f:
        f.write(f"{index} {os.environ.get('WORKSTATION_HOUSED')} {os.getcwd()}\n")
    if os.environ.get("ACCEPT_DIE_AT") == str(index):
        os._exit(9)
    rounds, arms = plan["rounds_per_batch"], plan["measure"]["arms"]
    samples = []
    for r in range(rounds):
        g = index * rounds + r
        order = arms if g % 2 == 0 else list(reversed(arms))
        for p, arm in enumerate(order):
            samples.append({"round": g, "position": p, "arm": arm, "threads": 4, "file": "corpus",
                            "wall": 1.0, "cpu": 1.0, "rss_kb": 1024, "hash": "h"})
    return {"samples": samples, "machine": {"governor": "performance"}}

def prepare_batch(plan):
    with open(os.environ["ACCEPT_LOG"], "a") as f:
        f.write(f"prepare {os.environ.get('WORKSTATION_HOUSED')}\n")

def verify_grid(plan, batches):
    got = [s["round"] for b in batches for s in b["samples"]]
    want = [g for g in range(plan["batches"] * plan["rounds_per_batch"]) for _ in plan["measure"]["arms"]]
    if got != want:
        raise ValueError("incomplete or reordered global grid")
"""


def coop_plan(candidate, batches=3):
    return {
        "schema": 2,
        "investigation": "explore--housed",
        "purpose": "mechanism",
        "batches": batches,
        "rounds_per_batch": 1,
        "warmups": 1,
        "batch_seconds": 300,
        "budget_seconds": 300 * batches,
        "roles": {"candidate": candidate},
        "measure": {"arms": ["mibz2", "workers"]},
    }


class Units(unittest.TestCase):
    """H2-H5 against the pure functions."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.home = self.tmp / "home"
        (self.home / ".config" / "workstation").mkdir(parents=True)
        self.env = {"HOME": str(self.home)}

    def cfg(self, text, **env):
        (self.home / ".config" / "workstation" / "housing").write_text(text)
        return housing.load_config({**self.env, **env})

    def test_config(self):
        self.assertEqual(housing.load_config(self.env)["backend"], "native")
        c = self.cfg("backend = podman\nmemory = 24g\n")
        self.assertEqual((c["memory"], c["swap"], c["pids"]), (24 << 30, 0, 4096))
        self.assertEqual(c["inputs"], ["corpora"])
        c = self.cfg("backend = podman\nmemory = 512m\nswap = 1g\npids = 128\ninputs = none\n")
        self.assertEqual(
            (c["memory"], c["swap"], c["pids"], c["inputs"]), (512 << 20, 1 << 30, 128, [])
        )
        self.assertIsNone(self.cfg("backend = podman\nmemory = none\n")["memory"])
        self.assertEqual(
            self.cfg("backend = podman\nmemory = 1g\n", WORKSTATION_HOUSING_MEM="3g")["memory"],
            3 << 30,
        )
        self.assertEqual(
            self.cfg("backend = podman\nmemory = 1g\n", WORKSTATION_HOUSING="native")["backend"],
            "native",
        )
        self.assertEqual(housing.parse_size("1048576", "x"), 1 << 20)
        for bad in (
            "backend = podman\n",  # no memory: no default
            "backend = podman\nmemory = 0\n",
            "backend = podman\nmemory = 1.5g\n",
            "backend = podman\nmemory = 4gb\n",
            "backend = podman\nmemory = -1g\n",
            "backend = docker\nmemory = 1g\n",
            "backend = podman\nmemory = 1g\ncolour = red\n",
            "backend = podman\nmemory = 1g\nmemory = 2g\n",
            "backend = podman\nmemory = none\nswap = 1g\n",
            "backend = podman\nmemory = 1g\npids = 10\n",
            "backend = podman\nmemory = 1g\ninputs = ../x\n",
            "backend = podman\nmemory = 1g\ninputs = .git\n",
            "backend = podman\nmemory = 1g\nextra = rel/path\n",
            "backend = podman\nmemory = 1g\nimage = $(boom)\n",
            "garbage\n",
        ):
            with self.subTest(bad=bad), self.assertRaises(housing.Malformed):
                self.cfg(bad)

    def plan(self, **cfg):
        repo = self.tmp / "repo"
        if not (repo / ".git").exists():
            (repo / "corpora").mkdir(parents=True, exist_ok=True)
            git(repo, "init", "-q")
            git(repo, "remote", "add", "origin", "https://github.com/lmmx/mibz2.git")
        staging = self.tmp / "state" / "mibz2" / "workstation" / "housing" / "r-x"
        for d in ("src/.git", "target", "out", "cargo-home"):
            (staging / d).mkdir(parents=True, exist_ok=True)
        runner, tool, vendor = (
            self.tmp / "runner",
            self.home / ".rustup" / "tc",
            self.tmp / "cache" / "vendor",
        )
        for d in (runner, tool, vendor):
            d.mkdir(parents=True, exist_ok=True)
        c = {
            "backend": "podman",
            "memory": 1 << 30,
            "swap": 0,
            "pids": 4096,
            "inputs": ["corpora"],
            "extra": [],
        }
        c.update(cfg)
        env = {**self.env, "XDG_STATE_HOME": str(self.tmp / "state")}
        return housing.plan_mounts(
            c, env, repo=repo, staging=staging, runner=runner, toolchain=tool, vendor=vendor
        )

    def test_mount_plan(self):
        mounts = self.plan()
        self.assertEqual(
            [(t, m) for _, t, m in mounts],
            [
                ("/work", "ro"),
                ("/work/.git", "rw"),
                ("/work/target", "rw"),
                ("/out", "rw"),
                ("/runner", "ro"),
                ("/opt/rust", "ro"),
                ("/cargo", "rw"),
                ("/vendor", "ro"),
                ("/work/corpora", "ro"),
            ],
        )
        data = self.tmp / "data" / "wiki"
        data.mkdir(parents=True)
        self.assertIn(
            (str(data), "/inputs/wiki", "ro"), [tuple(m) for m in self.plan(extra=[str(data)])]
        )
        (self.tmp / "link").symlink_to(data)
        ssh = self.home / ".ssh"
        ssh.mkdir()
        (self.home / ".local" / "state" / "workstation").mkdir(parents=True)
        for bad in (
            "/",
            str(self.home),
            str(self.home.parent),
            str(self.tmp / "link"),
            str(ssh),
            str(self.tmp / "state"),
            str(self.home / ".config"),
            str(self.tmp / "missing"),
            str(self.tmp / "repo" / ".git"),
            str(self.home / ".local"),
            str(self.tmp / "a:b"),
        ):
            with self.subTest(bad=bad), self.assertRaises(housing.Refusal):
                self.plan(extra=[bad])
        (self.tmp / "repo" / "corpora").rmdir()
        (self.tmp / "repo" / "corpora").symlink_to(data)
        with self.assertRaises(housing.Refusal):  # a symlinked input is refused, never followed
            self.plan()

    def spec(self):
        return {"repo_name": "mibz2", "image_id": "a" * 64, "selinux": ""}

    def test_argv(self):
        cfg = {"memory": 8 << 30, "swap": 0, "pids": 4096}
        mounts = self.plan()
        a = housing.run_argv(
            cfg, self.spec(), mounts, env={}, name="n", role="run", argv=["just", "x"]
        )
        for flag in (
            "--network=none",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--pids-limit=4096",
            "--userns=keep-id",
            "--read-only",
            "--pull=never",
            "--rm",
            "--init",
            f"--memory={8 << 30}",
            f"--memory-swap={8 << 30}",
            "--label=mibz2.housing=1",
            "--env=CARGO_NET_OFFLINE=true",
            "--http-proxy=false",
        ):
            self.assertIn(flag, a)
        self.assertEqual(a[-3:], ["a" * 64, "just", "x"])
        joined = " ".join(a)
        for forbidden in (
            "--privileged",
            "--pid=host",
            "--network=host",
            "--cap-add",
            "--cpus",
            "--cpu-quota",
            "--cpuset-cpus",
            "--env-host",
            "--preserve-fds",
            str(self.home) + ":",
        ):
            self.assertNotIn(forbidden, joined)
        self.assertEqual(len([x for x in a if x.startswith("--volume=")]), len(mounts))
        a = housing.run_argv(
            {**cfg, "memory": None, "swap": None},
            self.spec(),
            mounts,
            env={},
            name="n",
            role="run",
            argv=["x"],
        )
        self.assertIn("--network=none", a)  # (no container ever has a network)
        self.assertFalse(any(x.startswith("--memory") for x in a))

    def test_probe_verification(self):
        cfg = {"memory": 8 << 30, "swap": 0, "pids": 4096}
        mounts = self.plan()
        good = {
            "uid": 1000,
            "cap": {
                k: housing.ZERO_CAPS for k in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb")
            },
            "no_new_privs": "1",
            "memory_max": str(8 << 30),
            "swap_max": "0",
            "pids_max": "4096",
            "cpu_max": "max 100000",
            "affinity": [0, 1],
            "interfaces": ["lo"],
            "env": ["HOME", "PATH", "HOSTNAME", "container"],
            "mounts": [
                ["/", "ro", "overlay"],
                ["/proc", "rw", "proc"],
                ["/proc/kcore", "rw", "devtmpfs"],
                ["/dev/shm", "rw", "tmpfs"],
                ["/dev/null", "rw", "devtmpfs"],
                ["/etc/hosts", "rw", "ext4"],
                ["/run/.containerenv", "ro", "tmpfs"],
                ["/run/podman-init", "ro", "btrfs"],
            ]
            + [[t, m, "ext4"] for _, t, m in mounts],
        }
        self.assertEqual(housing.verify_probe(cfg, mounts, good, 1000, [0, 1]), [])
        # no memory limit: unlimited or (no delegated controller) absent; no cpu controller: no quota
        nolimit = {**cfg, "memory": None, "swap": None}
        for mem in ("max", None):
            loose = {**good, "memory_max": mem, "swap_max": mem, "cpu_max": None}
            self.assertEqual(housing.verify_probe(nolimit, mounts, loose, 1000, [0, 1]), [])
        for change in (
            {"memory_max": "max"},
            {"swap_max": "max"},
            {"pids_max": "max"},
            {"cpu_max": "50000 100000"},
            {"affinity": [0]},
            {"no_new_privs": "0"},
            {"uid": 0},
            {"interfaces": ["eth0", "lo"]},
            {"env": ["HOME", "GH_TOKEN"]},
            {"env": ["HOME", "https_proxy"]},  # (Podman's proxy pass-through, C5)
            {"mounts": good["mounts"] + [["/run/user/1000/podman/podman.sock", "rw", "tmpfs2"]]},
            {"mounts": good["mounts"] + [["/run/docker.sock", "rw", "ext4"]]},
            {"mounts": good["mounts"] + [["/tmp/host", "rw", "ext4"]]},
            {"cap": {**good["cap"], "CapBnd": "00000000a80425fb"}},
            {"mounts": good["mounts"] + [["/home/louis", "rw", "ext4"]]},
            {"mounts": [m if m[0] != "/work" else ["/work", "rw"] for m in good["mounts"]]},
            {"mounts": [m for m in good["mounts"] if m[0] != "/cargo"]},
            {"mounts": [m if m[0] != "/" else ["/", "rw"] for m in good["mounts"]]},
        ):
            with self.subTest(change=change):
                self.assertNotEqual(
                    housing.verify_probe(cfg, mounts, {**good, **change}, 1000, [0, 1]), []
                )

    def test_check_host(self):
        cfg = {"memory": 1 << 30}
        ok = {
            "host": {
                "security": {"rootless": True},
                "cgroupVersion": "v2",
                "cgroupControllers": ["memory", "pids"],
            }
        }
        housing.check_host(cfg, ok)
        for bad in (
            {"security": {"rootless": False}},
            {"cgroupVersion": "v1"},
            {"cgroupControllers": ["pids"]},
        ):
            with self.subTest(bad=bad), self.assertRaises(housing.Refusal):
                housing.check_host(cfg, {"host": {**ok["host"], **bad}})


class Lifecycle(unittest.TestCase):
    """H1, H5-H10 through the real waiter and runner."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        t = self.tmp
        for d in ("state", "config/workstation", "bin", "home", "fakestate"):
            (t / d).mkdir(parents=True)
        fake = t / "bin" / "podman"
        shutil.copy(HERE / "podman" / "fake_podman.py", fake)
        fake.chmod(0o755)
        (t / "bin" / "just").write_text(FAKE_JUST)
        (t / "bin" / "just").chmod(0o755)
        tc = (
            t
            / "home"
            / ".rustup"
            / "toolchains"
            / f"1.99.1-{os.uname().machine}-unknown-linux-gnu"
            / "bin"
        )
        tc.mkdir(parents=True)
        for n in ("cargo", "rustc"):
            (tc / n).write_text(STUB.format(name=n))
            (tc / n).chmod(0o755)
        (t / "measure.py").write_text(MEASURE)
        self.host_marks = t / "host-tools-ran"
        (t / "hostbin").mkdir()
        for n in ("rustc", "cargo", "rustup"):
            (t / "hostbin" / n).write_text(HOST_TOOL.format(mark=self.host_marks, name=n))
            (t / "hostbin" / n).chmod(0o755)
        (t / "crates").mkdir()
        data = crate(
            "demo", "1.0.0", {"Cargo.toml": '[package]\nname = "demo"\n', "src/lib.rs": "//\n"}
        )
        (t / "crates" / "demo-1.0.0.crate").write_bytes(data)
        (t / "crates" / "bad-demo-1.0.0.crate").write_bytes(data + b"tampered")
        self.demo_sum = hashlib.sha256(data).hexdigest()
        self.config = t / "config" / "workstation" / "housing"
        self.config.write_text("backend = podman\nmemory = 8g\n")
        self.log, self.alog = t / "podman.log", t / "accept.log"
        self.env = {
            **os.environ,
            "HOME": str(t / "home"),
            "XDG_STATE_HOME": str(t / "state"),
            "XDG_CONFIG_HOME": str(t / "config"),
            "PATH": f"{t / 'hostbin'}:{t / 'bin'}:{os.environ['PATH']}",
            "FAKE_PODMAN_HOST_ONLY": str(t / "hostbin"),
            "WORKSTATION_PODMAN": str(fake),
            "FAKE_PODMAN_LOG": str(self.log),
            "FAKE_PODMAN_STATE": str(t / "fakestate"),
            "AWAIT_SUBMIT_NOTICES": "1",
            "GH_TOKEN": "sentinel-not-a-token",
            "https_proxy": "http://user:pw@proxy.invalid:3128",
            "WORKSTATION_HOUSING_CRATES": f"file://{t}/crates/{{name}}-{{version}}.crate",
            "ACCEPT_LOG": str(self.alog),
            "COOP_MEASURE_MODULE": str(t / "measure.py"),
            "FAKE_PODMAN_PASS": "COOP_MEASURE_MODULE,ACCEPT_LOG,ACCEPT_DIE_AT",
            "GIT_AUTHOR_NAME": "T",
            "GIT_AUTHOR_EMAIL": "t@example.com",
            "GIT_COMMITTER_NAME": "T",
            "GIT_COMMITTER_EMAIL": "t@example.com",
        }
        for k in (
            "GH",
            "EVIDENCE_REPO",
            "EVIDENCE_CHANNEL",
            "EVIDENCE_REMOTE",
            "WORKSTATION_LOCK_FD",
            "WORKSTATION_ATTEMPT",
            "XDG_CACHE_HOME",
            "RUN_QUEUE_COPY",
            "AWAIT_SUBMIT_COPY",
            "WORKSTATION_HOUSING",
            "WORKSTATION_HOUSING_MEM",
            "WORKSTATION_HOUSING_SWAP",
            "WORKSTATION_HOUSING_STAGING",
            "RUSTUP_HOME",
            "XDG_RUNTIME_DIR",
        ):
            self.env.pop(k, None)
        self.origin = t / "lmmx" / "mibz2.git"
        self.origin.parent.mkdir()
        git(t, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.dev = t / "dev"
        git(t, "clone", "-q", str(self.origin), str(self.dev), env=self.env)
        for d in ("bench/cooperative", "bench/podman", "frontier/tools", "recipes", "corpora"):
            (self.dev / d).mkdir(parents=True)
        for f in SCRIPTS:
            shutil.copy(HERE / f, self.dev / "bench" / f)
        for f in PODMAN_FILES:
            shutil.copy(HERE / "podman" / f, self.dev / "bench" / "podman" / f)
        shutil.copy(
            ROOT / "frontier" / "tools" / "experiment_lifecycle.py", self.dev / "frontier" / "tools"
        )
        (self.dev / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "1.99.1"\n')
        lock = (
            'version = 4\n\n[[package]]\nname = "demo"\nversion = "1.0.0"\n'
            'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
            f'checksum = "{self.demo_sum}"\n\n[[package]]\nname = "mibz2"\nversion = "0.1.0"\n'
        )
        (self.dev / "Cargo.lock").write_text(lock)
        (self.dev / "tools" / "x").mkdir(parents=True)
        (self.dev / "tools" / "x" / "Cargo.lock").write_text(
            'version = 4\n\n[[package]]\nname = "g"\nversion = "0.1.0"\n'
            'source = "git+https://example.invalid/g#abc"\n'
        )
        (self.dev / "recipes" / f"{ATOMIC}.sh").write_text(RECIPE)
        (self.dev / ".gitignore").write_text("target/\n__pycache__/\ncorpora/\n")
        self.variant = self.commit("the implementation")
        self.ws = t / "workstation" / "mibz2"
        git(t, "clone", "-q", str(self.origin), str(self.ws), env=self.env)
        (self.ws / "corpora").mkdir()
        (self.ws / "corpora" / "wiki.bz2").write_text("corpus")
        self.state = t / "state" / "mibz2" / "workstation"

    def commit(self, msg):
        git(self.dev, "add", "-A", env=self.env)
        git(self.dev, "commit", "-q", "--allow-empty", "-m", msg, env=self.env)
        git(self.dev, "push", "-q", "origin", "HEAD:master", env=self.env)
        return git(self.dev, "rev-parse", "HEAD", env=self.env)

    def register(self, recipes, plans=None):
        for recipe, p in (plans or {}).items():
            (self.dev / "bench" / "cooperative" / f"{recipe}.json").write_text(json.dumps(p))
        lines = ["# repo: lmmx/mibz2", "# receipts: evidence"] + [
            f"{r}  master  {r}" for r in recipes
        ]
        (self.dev / "bench" / "workstation-queue.txt").write_text("\n".join(lines) + "\n")
        pin = self.commit("register")
        for recipe in recipes:
            git(self.dev, "tag", "-f", f"ready/{recipe}", pin, env=self.env)
            git(self.dev, "push", "-q", "-f", "origin", f"refs/tags/ready/{recipe}", env=self.env)
        return pin

    def waiter(self, recipe, at="origin/master", **env):
        git(self.ws, "fetch", "-q", "origin", env=self.env)
        git(self.ws, "checkout", "-q", "--detach", at, env=self.env)
        return subprocess.run(
            [
                "bash",
                str(self.ws / "bench" / "await-submit.sh"),
                recipe,
                "master",
                "--no-suspend",
                "--hours",
                "0",
            ],
            cwd=self.ws,
            env={**self.env, **env},
            capture_output=True,
            text=True,
            timeout=300,
        )

    def calls(self, role=None):
        if not self.log.exists():
            return []
        rows = [json.loads(line) for line in self.log.read_text().splitlines()]
        return [r for r in rows if role is None or r.get("role") == role]

    def receipts(self, recipe):
        if not git(self.dev, "ls-remote", "origin", "refs/heads/evidence", env=self.env):
            return []
        git(
            self.dev,
            "fetch",
            "-q",
            "origin",
            "+refs/heads/evidence:refs/remotes/origin/evidence",
            env=self.env,
        )
        names = git(
            self.dev,
            "ls-tree",
            "-r",
            "--name-only",
            "origin/evidence",
            f"receipts/{recipe}/",
            env=self.env,
        )
        return sorted(Path(n).name for n in names.split())

    def bundle(self, path):
        raw = subprocess.run(
            ["git", "show", f"origin/evidence:{path}"],
            cwd=self.dev,
            capture_output=True,
            check=True,
        ).stdout
        out = self.tmp / "b.tar.gz"
        out.write_bytes(raw)
        with tarfile.open(out) as tf:
            return {
                Path(m.name).name: tf.extractfile(m).read().decode()
                for m in tf.getmembers()
                if m.isfile()
            }

    def test_atomic_housed_run(self):
        pin = self.register([ATOMIC])
        r = self.waiter(ATOMIC, at=self.variant)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("housing: podman", r.stdout)
        # (H5) only the probe precedes the run; no container has a network
        roles = [c["role"] for c in self.calls() if c["call"] == "run"]
        self.assertEqual(roles, ["probe", "run"])
        _, run = [c for c in self.calls() if c["call"] == "run"]
        self.assertEqual(run["cmd"], ["just", ATOMIC])
        for flag in (
            "--network=none",
            "--http-proxy=false",
            "--cap-drop=ALL",
            "--read-only",
            f"--memory={8 << 30}",
        ):
            self.assertIn(flag, run["flags"])
        # dependencies vendored on the host from the lockfile, checked, mounted read-only
        vendor = self.tmp / "home" / ".cache" / "mibz2" / "workstation" / "housing" / "vendor"
        self.assertEqual(
            json.loads((vendor / "demo-1.0.0" / ".cargo-checksum.json").read_text()),
            {"files": {}, "package": self.demo_sum},
        )
        self.assertTrue((vendor / "demo-1.0.0" / "src" / "lib.rs").is_file())
        self.assertIn(f"--volume={vendor}:/vendor:ro", run["flags"])
        self.assertIn("not vendored", r.stdout)  # the git dependency is named, not fetched
        # (C1/C2) the host checkout never moves to the pin, and no host toolchain tool ran
        self.assertEqual(git(self.ws, "rev-parse", "HEAD", env=self.env), self.variant)
        self.assertFalse(
            self.host_marks.exists(),
            self.host_marks.read_text() if self.host_marks.exists() else "",
        )
        # (H6) receipts as a native run; the bundle carries housing.json; the host checkout untouched
        self.assertEqual(
            self.receipts(ATOMIC)[-3:], ["ended.json", "evidence.json", "started.json"]
        )
        files = self.bundle(f"{ATOMIC}/20261204T000000Z.tar.gz")
        h = json.loads(files["housing.json"])
        self.assertEqual((h["identity"]["memory_bytes"], h["identity"]["swap_bytes"]), (8 << 30, 0))
        self.assertEqual(h["pin"], pin)
        self.assertIn(["/work", "ro"], h["identity"]["mounts"])
        self.assertIn(["/work/corpora", "ro"], h["identity"]["mounts"])
        self.assertIn("housed=1", files["env.txt"])
        self.assertIn("token=absent", files["env.txt"])  # the host's GH_TOKEN never reaches it
        self.assertIn("offline=true", files["env.txt"])
        self.assertIn("vendor=2", files["cargo.txt"])  # (replace-with and its source)
        self.assertNotIn("proxy", files["env.txt"])
        self.assertNotIn("/home", files["housing.json"])  # no host paths are published
        self.assertEqual(files["commit.txt"].strip(), pin)
        self.assertFalse((self.ws / "target").exists())
        self.assertEqual(git(self.ws, "status", "--porcelain", env=self.env), "")
        # one attempt only: a second dispatch refuses before anything (nothing re-prepared)
        before = len(self.calls("run"))
        again = self.waiter(ATOMIC)
        self.assertEqual(again.returncode, 5, again.stdout)
        self.assertEqual(len(self.calls("run")), before)
        # the staging keeps the collected bundle, not the source or build tree
        staging = self.state / "housing" / f"{ATOMIC}-{pin}"
        self.assertFalse((staging / "src").exists())
        self.assertTrue((staging / "bundles" / ATOMIC / "20261204T000000Z.tar.gz").is_file())

    def test_refusals_consume_nothing(self):
        pin = self.register([ATOMIC])
        cases = [
            {"FAKE_PODMAN_INFO_RC": "1"},
            {"WORKSTATION_PODMAN": str(self.tmp / "no-podman")},
            {"FAKE_PODMAN_NO_IMAGE": "1"},
            {
                "FAKE_PODMAN_INFO": json.dumps(
                    {
                        "host": {
                            "security": {"rootless": True},
                            "cgroupVersion": "v2",
                            "cgroupControllers": ["pids"],
                        }
                    }
                )
            },
            {
                "FAKE_PODMAN_INFO": json.dumps(
                    {
                        "host": {
                            "security": {"rootless": False},
                            "cgroupVersion": "v2",
                            "cgroupControllers": ["memory", "pids"],
                        }
                    }
                )
            },
            {
                "WORKSTATION_HOUSING_CRATES": f"file://{self.tmp}/crates/bad-{{name}}-{{version}}.crate"
            },
            {"WORKSTATION_HOUSING_CRATES": f"file://{self.tmp}/crates/absent-{{name}}.crate"},
            {"FAKE_PODMAN_PROBE": json.dumps({"env": ["HOME", "PATH", "http_proxy"]})},
            {"FAKE_PODMAN_PROBE": json.dumps({"memory_max": "max"})},
            {"FAKE_PODMAN_PROBE": json.dumps({"interfaces": ["eth0", "lo"]})},
            {"FAKE_PODMAN_PROBE": json.dumps({"cpu_max": "200000 100000"})},
            {
                "FAKE_PODMAN_PROBE": json.dumps(
                    {"mounts": [["/", "ro", "overlay"], ["/home", "rw", "ext4"]]}
                )
            },
        ]
        for env in cases:
            with self.subTest(env=env):
                r = self.waiter(ATOMIC, **env)
                self.assertEqual(r.returncode, 5, r.stdout + r.stderr)
                self.assertIn("nothing was run", r.stdout)
                self.assertFalse((self.state / "ran" / f"{ATOMIC}-{pin}").exists())
                self.assertEqual(self.calls("run"), [])
        self.config.write_text("backend = podman\n")  # no memory setting: malformed
        r = self.waiter(ATOMIC)
        self.assertEqual(r.returncode, 5, r.stdout + r.stderr)
        self.assertFalse((self.state / "ran" / f"{ATOMIC}-{pin}").exists())
        self.assertEqual(self.receipts(ATOMIC), [])
        # and once it can be established, the same entry runs: nothing was consumed
        self.config.write_text("backend = podman\nmemory = 8g\n")
        r = self.waiter(ATOMIC)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(len(self.calls("run")), 1)

    def test_native_default_unchanged(self):
        self.config.unlink()
        self.register([ATOMIC])
        r = self.waiter(ATOMIC)
        # native: `just submit` (the fake just has no such recipe file) runs on the host; no podman
        self.assertNotIn("housing:", r.stdout)
        # (only the orphan sweep asks Podman anything; no container runs)
        self.assertEqual({c["call"] for c in self.calls()}, {"ps"})
        self.assertIn("running: just submit", r.stdout)

    def test_launch_failure_after_marker_is_a_failed_run(self):
        pin = self.register([ATOMIC])
        r = self.waiter(ATOMIC, FAKE_PODMAN_RUN_RC="125")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertTrue((self.state / "ran" / f"{ATOMIC}-{pin}").exists())
        self.assertIn("ended.json", self.receipts(ATOMIC))
        again = self.waiter(ATOMIC)
        self.assertEqual(again.returncode, 5)  # never retried
        self.assertEqual(len(self.calls("run")), 1)

    def test_cooperative_housed_yield_resume_and_regime(self):
        pin = self.register([COOP], {COOP: coop_plan(self.variant)})
        codes = [self.waiter(COOP).returncode for _ in range(3)]
        self.assertEqual(codes, [75, 75, 0], self.alog.read_text() if self.alog.exists() else "")
        lines = self.alog.read_text().splitlines()
        measured = [line.split() for line in lines if not line.startswith("prepare")]
        self.assertEqual([m[0] for m in measured], ["0", "1", "2"])
        self.assertTrue(all(m[1] == "1" for m in measured))  # measured in the (stand-in) container
        staging = self.state / "housing" / f"{COOP}-{pin}"
        self.assertTrue(all(m[2] == str(staging / "src") for m in measured))
        self.assertEqual(sum(line.startswith("prepare 1") for line in lines), 3)
        inner = [c["cmd"] for c in self.calls("run")]
        self.assertTrue(
            all(c[:3] == ["python3", "-I", "/runner/bench/podman/coop_inner.py"] for c in inner)
        )
        self.assertEqual(sorted({c[3] for c in inner}), ["facts", "measure", "prepare"])
        # (H7) state and markers on the host only; identity carries the regime (H9)
        mark = self.state / "ran" / f"{COOP}-{pin}"
        ident = json.loads((mark / "batches" / "identity.json").read_text())
        self.assertEqual(ident["housing"]["memory_bytes"], 8 << 30)
        self.assertTrue((mark / "batches" / "complete").exists())
        names = self.receipts(COOP)
        self.assertEqual(
            [n for n in names if n.startswith("batch-")],
            ["batch-0000.json", "batch-0001.json", "batch-0002.json"],
        )
        self.assertIn("evidence.json", names)
        attempt = json.loads(
            git(
                self.dev,
                "show",
                f"origin/evidence:receipts/{COOP}/"
                + git(
                    self.dev,
                    "ls-tree",
                    "--name-only",
                    "origin/evidence",
                    f"receipts/{COOP}/",
                    env=self.env,
                ).split("/")[-1]
                + "/evidence.json",
                env=self.env,
            )
        )
        final = self.bundle(attempt["bundle"])
        self.assertEqual(json.loads(final["housing.json"])["identity"]["memory_bytes"], 8 << 30)
        # (C2) the toolchain record is the container's; no host rustc, cargo or rustup ran
        self.assertIn("rustc 1.99.1 (stub)", final["toolchain.txt"])
        self.assertFalse(self.host_marks.exists())
        for v in ("measure", "facts", "prepare"):  # mount-scoped results, never host state
            self.assertFalse((mark / f"{v}.json").exists())

    def test_regime_change_refuses_resume(self):
        self.register([COOP], {COOP: coop_plan(self.variant)})
        self.assertEqual(self.waiter(COOP).returncode, 75)
        self.config.write_text("backend = podman\nmemory = 16g\n")
        r = self.waiter(COOP)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("changed registration or host regime", r.stdout + r.stderr)
        self.assertEqual(len([x for x in self.alog.read_text().split("\n") if x[:1].isdigit()]), 1)

    def test_measurement_death_keeps_inflight(self):
        pin = self.register([COOP], {COOP: coop_plan(self.variant)})
        self.assertEqual(self.waiter(COOP).returncode, 75)
        r = self.waiter(COOP, ACCEPT_DIE_AT="1")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        mark = self.state / "ran" / f"{COOP}-{pin}"
        self.assertTrue((mark / "batches" / "inflight").exists())
        self.assertFalse((mark / "resumable").exists())
        again = self.waiter(COOP)
        self.assertEqual(again.returncode, 5)  # the attempt is not measured again
        self.assertEqual(
            [x.split()[0] for x in self.alog.read_text().splitlines() if x[:1].isdigit()],
            ["0", "1"],
        )

    def test_interrupt_and_orphans(self):
        pin = self.register([ATOMIC])
        git(self.ws, "fetch", "-q", "origin", env=self.env)
        git(self.ws, "checkout", "-q", "--detach", pin, env=self.env)
        runner = self.tmp / "runner"
        subprocess.run(
            f"git -C {self.ws} archive {pin} bench frontier | tar -x -C {runner}"
            if runner.mkdir() is None
            else "",
            shell=True,
            check=True,
        )
        staging = self.tmp / "state" / "mibz2" / "workstation" / "housing" / "x"
        hp = runner / "bench" / "podman" / "housing.py"
        # an orphan from a killed waiter, and an unrelated host process
        orphan = subprocess.Popen(["sleep", "300"], start_new_session=True)
        unrelated = subprocess.Popen(["sleep", "300"])
        self.addCleanup(lambda: [p.kill() for p in (orphan, unrelated)])
        (self.tmp / "fakestate" / "housing-mibz2-orphan").write_text(str(orphan.pid))
        p = subprocess.run(
            [
                sys.executable,
                hp,
                "prepare",
                "--repo",
                self.ws,
                "--recipe",
                ATOMIC,
                "--pin",
                pin,
                "--runner",
                runner,
                "--staging",
                staging,
            ],
            env=self.env,
            capture_output=True,
            text=True,
        )
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("removed 1 orphaned", p.stdout)
        # (C1) the execution clone shares no object file with the host checkout, and has no remote
        host_objects = {
            (st.st_dev, st.st_ino)
            for st in (f.stat() for f in (self.ws / ".git" / "objects").rglob("*") if f.is_file())
        }
        clone = staging / "src" / ".git"
        clone_objects = {
            (st.st_dev, st.st_ino)
            for st in (f.stat() for f in (clone / "objects").rglob("*") if f.is_file())
        }
        self.assertTrue(clone_objects)
        self.assertEqual(host_objects & clone_objects, set())
        self.assertNotIn("[remote", (clone / "config").read_text())
        self.assertFalse((clone / "hooks").exists())
        self.assertIsNotNone(orphan.wait(timeout=10))
        self.assertIsNone(unrelated.poll())
        run = subprocess.Popen(
            [sys.executable, hp, "run", "--staging", staging, "--", "sleep", "300"], env=self.env
        )
        for _ in range(100):
            if any((self.tmp / "fakestate").iterdir()):
                break
            time.sleep(0.05)
        run.send_signal(signal.SIGTERM)
        self.assertEqual(run.wait(timeout=20), 128 + signal.SIGTERM)
        self.assertEqual(list((self.tmp / "fakestate").iterdir()), [])
        self.assertIsNone(unrelated.poll())
        rm = [c for c in self.calls() if c["call"] == "rm"]
        self.assertTrue(any(a.startswith("housing-mibz2-") for c in rm for a in c["args"]))
        t = subprocess.run(
            [
                sys.executable,
                hp,
                "run",
                "--staging",
                staging,
                "--timeout",
                "1",
                "--",
                "sleep",
                "300",
            ],
            env=self.env,
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(t.returncode, 124)
        self.assertEqual(list((self.tmp / "fakestate").iterdir()), [])

    def test_waiter_sigterm_reaches_the_container(self):
        (self.dev / "recipes" / "bench-sleep.sh").write_text("sleep 300\n")
        pin = self.register(["bench-sleep"])
        git(self.ws, "fetch", "-q", "origin", env=self.env)
        git(self.ws, "checkout", "-q", "--detach", "origin/master", env=self.env)
        w = subprocess.Popen(
            [
                "bash",
                str(self.ws / "bench" / "await-submit.sh"),
                "bench-sleep",
                "master",
                "--no-suspend",
                "--hours",
                "0",
            ],
            cwd=self.ws,
            env=self.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        for _ in range(400):
            if any((self.tmp / "fakestate").iterdir()):
                break
            time.sleep(0.05)
        self.assertTrue(any((self.tmp / "fakestate").iterdir()))
        w.send_signal(signal.SIGTERM)
        out, _ = w.communicate(timeout=60)
        self.assertEqual(list((self.tmp / "fakestate").iterdir()), [], out)
        self.assertIn("RUN FAILED", out)
        self.assertTrue(
            (self.state / "ran" / f"bench-sleep-{pin}").exists()
        )  # consumed, not retried

    def test_collect_refuses_unsafe_bundles(self):
        pin = self.register([ATOMIC])
        r = self.waiter(ATOMIC, FAKE_PODMAN_RUN_RC="0")  # ran nothing: no bundle
        self.assertEqual(r.returncode, 1)
        self.assertIn("made 0 bundles", r.stdout + r.stderr)
        staging = self.state / "housing" / f"{ATOMIC}-{pin}"
        out, target = staging / "out", staging / "target"
        for d in (out, target / "r"):
            d.mkdir(parents=True, exist_ok=True)
        (staging / "spec.json").write_text(
            json.dumps({"regime": {}, "recipe": ATOMIC, "pin": pin, "staging": str(staging)})
        )
        secret = self.tmp / "secret.tar.gz"
        secret.write_text("x")
        (target / "r" / "a.tar.gz").symlink_to(secret)
        for listing in (
            "/work/target/r/a.tar.gz\n",
            f"{secret}\n",
            "/work/target/../../x.tar.gz\n",
        ):
            (out / "submit-bundles").write_text(listing)
            with self.subTest(listing=listing), self.assertRaises(housing.Refusal):
                housing.collect(staging)

    def test_manual_submit_refuses_under_podman(self):
        text = (ROOT / ".just" / "submit.just").read_text()
        body = text.split("submit recipe *args:\n", 1)[1]
        lines = [line[4:] for line in body.splitlines()]
        guard = "\n".join(lines[: lines.index("fi") + 1]).replace("{{ recipe }}", "bench-x")
        script = self.tmp / "guard.sh"
        script.write_text(guard + "\necho PASSED\n")
        r = subprocess.run(["bash", script], env=self.env, capture_output=True, text=True)
        self.assertEqual(r.returncode, 1)
        self.assertIn("not run natively", r.stdout)
        r = subprocess.run(
            ["bash", script],
            env={**self.env, "WORKSTATION_HOUSING": "native"},
            capture_output=True,
            text=True,
        )
        self.assertEqual((r.returncode, r.stdout.strip()), (0, "PASSED"))

    def test_runner_refuses_repositories_without_housing(self):
        self.register([ATOMIC])
        other_origin = self.tmp / "lmmx" / "other.git"
        git(self.tmp, "init", "-q", "--bare", "-b", "master", str(other_origin))
        od = self.tmp / "otherdev"
        git(self.tmp, "clone", "-q", str(other_origin), str(od), env=self.env)
        (od / "bench").mkdir()
        for f in SCRIPTS:
            shutil.copy(HERE / f, od / "bench" / f)
        (od / "bench" / "workstation-queue.txt").write_text(
            "# repo: lmmx/other\n# receipts: evidence\nbench-o master o\n"
        )
        git(od, "add", "-A", env=self.env)
        git(od, "commit", "-q", "-m", "x", env=self.env)
        git(od, "push", "-q", "origin", "HEAD:master", env=self.env)
        git(od, "tag", "ready/bench-o", env=self.env)
        git(od, "push", "-q", "origin", "refs/tags/ready/bench-o", env=self.env)
        ows = self.tmp / "workstation" / "other"
        git(self.tmp, "clone", "-q", str(other_origin), str(ows), env=self.env)
        r = subprocess.run(
            [
                "bash",
                str(HERE / "run-queue.sh"),
                "--no-suspend",
                "--repo",
                str(self.ws),
                "--repo",
                str(ows),
            ],
            cwd=self.tmp,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=600,
        )
        self.assertIn("[other] bench-o: refused: housing unsupported", r.stdout)
        self.assertIn("[mibz2] bench-housed: ran: passed", r.stdout)
        self.assertFalse(
            (self.tmp / "state" / "other" / "workstation" / "ran").exists()
            and any((self.tmp / "state" / "other" / "workstation" / "ran").iterdir())
        )


if __name__ == "__main__":
    unittest.main()
