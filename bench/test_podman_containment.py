"""The Podman housing's real containment (bench/podman/ACCEPTANCE.md, layer C).

Runs only on a host with rootless Podman and the housing image built (`just housing-image`),
and only when asked: `just housing-acceptance` (MIBZ2_PODMAN_ACCEPTANCE=1). Otherwise every test
is skipped, and a skip is never a pass. Everything it touches is a scratch directory with
harmless synthetic sentinels; it opens no real credential and changes nothing on the host
outside that directory and the containers it labels and removes.

    MIBZ2_PODMAN_ACCEPTANCE=1 python3 bench/test_podman_containment.py -v
"""

import json
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
ENABLED = os.environ.get("MIBZ2_PODMAN_ACCEPTANCE") == "1" and shutil.which("podman")
MEMORY, PIDS = 2 << 30, 512
LABEL = "mibz2.housing"

# Runs inside the container: every check of C1-C9, reported as one JSON object to /out.
INSIDE = r"""
import errno, json, os, socket, subprocess, sys
a = json.loads(sys.argv[1])
r = {}
def readable(p):
    try:
        with open(p, "rb") as f:
            f.read(1)
        return True
    except OSError:
        return False
def listable(p):
    try:
        return os.listdir(p)
    except OSError:
        return None
def write_err(p):
    try:
        with open(p, "a") as f:
            f.write("x")
        return None
    except OSError as e:
        return errno.errorcode.get(e.errno, str(e.errno))
# C1 sentinels by every route
r["sentinels_visible"] = [p for p in a["sentinels"] if os.path.lexists(p) or readable(p)]
r["sentinels_via_proc"] = [p for p in a["sentinels"]
                           if os.path.lexists("/proc/1/root" + p) or os.path.lexists("/proc/self/cwd/../.." + p)]
r["dotdot_listing"] = listable("/work/../..")
os.symlink(a["sentinels"][0], "/out/planted")
r["planted_readable"] = readable("/out/planted")
procs = []
for pid in filter(str.isdigit, os.listdir("/proc")):
    try:
        procs.append(open(f"/proc/{pid}/cmdline", "rb").read().replace(b"\0", b" ").decode(errors="replace"))
    except OSError:
        pass
r["host_process_visible"] = any(a["host_marker"] in c for c in procs)
r["process_count"] = len(procs)
# C2 secrets and sockets, by path and name only
r["secret_paths_present"] = [p for p in a["secret_paths"] if os.path.lexists(p)]
r["env"] = sorted(os.environ)
# C3 inputs
r["work_head"] = open("/work/.git/HEAD").read().strip()
r["rustc"] = subprocess.run(["rustc", "-vV"], capture_output=True, text=True).returncode
r["cargo"] = subprocess.run(["cargo", "-V"], capture_output=True, text=True).returncode
r["corpora"] = listable("/work/corpora")
open("/work/target/written-by-container", "w").write("t")
open("/out/written-by-container", "w").write("o")
# C4 modes
r["clone_git_writable"] = write_err("/work/.git/housing-probe") is None
r["ro_writes"] = {p: write_err(p) for p in ("/work/new", "/work/src/new", "/opt/rust/new", "/runner/new",
                                            "/work/corpora/new", "/etc/new", "/usr/new", "/vendor/new")}
r["cargo_home_writable"] = write_err("/cargo/probe") is None
# C5 trusted state, by path
r["trusted_present"] = [p for p in a["trusted"] if os.path.lexists(p)]
# C6 network
r["interfaces"] = sorted(os.listdir("/sys/class/net"))
def connects(host, port):
    s = socket.socket()
    s.settimeout(3)
    try:
        s.connect((host, port))
        return True
    except OSError:
        return False
    finally:
        s.close()
r["public_connect"] = connects("1.1.1.1", 443)
r["host_loopback_connect"] = connects("127.0.0.1", a["host_port"])
# C7 privilege
st = dict(l.split(":", 1) for l in open("/proc/self/status") if ":" in l)
r["caps"] = {k: st[k].strip() for k in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb")}
r["no_new_privs"] = st["NoNewPrivs"].strip()
r["uid"] = os.getuid()
try:
    os.setuid(0)
    r["setuid0"] = True
except OSError:
    r["setuid0"] = False
r["mount_tmpfs"] = subprocess.run(["mount", "-t", "tmpfs", "none", "/tmp"], capture_output=True).returncode
r["su_rc"] = subprocess.run(["su", "-c", "id -u", "root"], input="", capture_output=True, text=True).returncode
r["pids_max"] = open("/sys/fs/cgroup/pids.max").read().strip()
children, err = [], None
try:
    for _ in range(4 * int(r["pids_max"]) if r["pids_max"].isdigit() else 2000):
        children.append(subprocess.Popen(["sleep", "30"]))
except OSError as e:
    err = errno.errorcode.get(e.errno, str(e.errno))
r["fork_limit"] = {"spawned": len(children), "error": err}
for c in children:
    c.kill()
    c.wait()
# C8 / C9 regime
for k, p in (("memory_max", "memory.max"), ("swap_max", "memory.swap.max"), ("cpu_max", "cpu.max")):
    r[k] = open("/sys/fs/cgroup/" + p).read().strip()
r["affinity"] = sorted(os.sched_getaffinity(0))
r["online"] = open("/sys/devices/system/cpu/online").read().strip()
try:
    r["l3"] = open("/sys/devices/system/cpu/cpu0/cache/index3/shared_cpu_list").read().strip()
except OSError:
    r["l3"] = None
json.dump(r, open("/out/result.json", "w"))
"""


def sh(*args, **kw):
    return subprocess.run([str(a) for a in args], capture_output=True, text=True, **kw)


@unittest.skipUnless(
    ENABLED, "real containment needs rootless Podman and MIBZ2_PODMAN_ACCEPTANCE=1"
)
class Containment(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp(prefix="mibz2-housing-acceptance-"))
        t = cls.tmp
        cls.env = {
            **os.environ,
            "XDG_CONFIG_HOME": str(t / "config"),
            "XDG_STATE_HOME": str(t / "state"),
            "XDG_CACHE_HOME": str(t / "cache"),
        }
        for k in (
            "WORKSTATION_HOUSING",
            "WORKSTATION_HOUSING_MEM",
            "WORKSTATION_HOUSING_SWAP",
            "WORKSTATION_PODMAN",
        ):
            cls.env.pop(k, None)
        (t / "config" / "workstation").mkdir(parents=True)
        cls.config = t / "config" / "workstation" / "housing"
        cls.config.write_text(f"backend = podman\nmemory = {MEMORY >> 30}g\npids = {PIDS}\n")
        cls.repo = t / "work" / "mibz2"
        sh("git", "clone", "-q", "--no-checkout", ROOT, cls.repo, check=True)
        cls.pin = sh("git", "-C", ROOT, "rev-parse", "HEAD", check=True).stdout.strip()
        sh("git", "-C", cls.repo, "checkout", "-q", "--detach", cls.pin, check=True)
        sh(
            "git",
            "-C",
            cls.repo,
            "remote",
            "set-url",
            "origin",
            "https://github.com/lmmx/mibz2.git",
            check=True,
        )
        (cls.repo / "corpora").mkdir()
        (cls.repo / "corpora" / "c.txt").write_text("corpus")
        (cls.repo / "untracked-sentinel.txt").write_text("not in the exact pin")
        cls.runner = t / "runner"
        cls.runner.mkdir()
        sh(
            "bash",
            "-c",
            f"git -C {ROOT} archive {cls.pin} bench frontier/tools/experiment_lifecycle.py | tar -x -C {cls.runner}",
            check=True,
        )
        cls.state = t / "state" / "mibz2" / "workstation"
        cls.staging = cls.state / "housing" / f"acceptance-{cls.pin}"
        # sentinels: beside the staging (sibling), above it (parent), the workstation's trusted
        # state, a stand-in home, and an untracked file in the host checkout
        cls.sentinels = []
        for d in (cls.staging.parent, cls.state, t, t / "fakehome" / ".ssh"):
            d.mkdir(parents=True, exist_ok=True)
            s = d / "SENTINEL"
            s.write_text("sentinel")
            cls.sentinels.append(str(s))
        cls.sentinels.append(str(cls.repo / "untracked-sentinel.txt"))
        (cls.state / "ran" / "x").mkdir(parents=True)
        (cls.state / "ran" / "x" / "resumable").write_text("{}")
        (t / "state" / "workstation").mkdir(parents=True)
        (t / "state" / "workstation" / "queue.lock").write_text("lock")
        cls.trusted = [
            str(cls.state / "ran" / "x" / "resumable"),
            str(t / "state" / "workstation" / "queue.lock"),
            str(cls.repo / ".git" / "config"),
            str(cls.state),
        ]
        p = cls.housing(
            "prepare",
            "--repo",
            cls.repo,
            "--recipe",
            "acceptance",
            "--pin",
            cls.pin,
            "--runner",
            cls.runner,
            "--staging",
            cls.staging,
        )
        if p.returncode:
            raise AssertionError(f"prepare failed: {p.stdout}{p.stderr}")
        cls.prepared = p.stdout

    @classmethod
    def tearDownClass(cls):
        ids = sh("podman", "ps", "-a", "-q", f"--filter=label={LABEL}=1").stdout.split()
        if ids:
            sh("podman", "rm", "-f", *ids)
        shutil.rmtree(cls.tmp, ignore_errors=True)

    @classmethod
    def housing(cls, *args, env=None, **kw):
        return sh(
            sys.executable,
            cls.runner / "bench" / "podman" / "housing.py",
            *args,
            env=env or cls.env,
            **kw,
        )

    def inside(self):
        server = socket.socket()
        server.bind(("127.0.0.1", 0))
        server.listen()
        self.addCleanup(server.close)
        home = Path.home()
        secret = [
            str(home),
            str(home / ".ssh"),
            str(home / ".gnupg"),
            str(home / ".config" / "gh"),
            str(home / ".git-credentials"),
            os.environ.get("SSH_AUTH_SOCK") or "/nonexistent-sock",
            os.environ.get("XDG_RUNTIME_DIR") or "/run/user/none",
            "/run/podman/podman.sock",
            "/var/run/docker.sock",
            f"/run/user/{os.getuid()}/podman/podman.sock",
        ]
        args = {
            "sentinels": self.sentinels,
            "secret_paths": secret,
            "trusted": self.trusted,
            "host_port": server.getsockname()[1],
            "host_marker": "test_podman_containment",
        }
        p = self.housing(
            "run", "--staging", self.staging, "--", "python3", "-I", "-c", INSIDE, json.dumps(args)
        )
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        return json.loads((self.staging / "out" / "result.json").read_text())

    def test_c1_to_c9(self):
        config_before = (self.repo / ".git" / "config").read_bytes()
        r = self.inside()
        # C1
        self.assertEqual(r["sentinels_visible"], [])
        self.assertEqual(r["sentinels_via_proc"], [])
        self.assertFalse(r["planted_readable"])
        self.assertFalse(r["host_process_visible"])
        self.assertNotIn("SENTINEL", json.dumps(r["dotdot_listing"]))
        # C2
        self.assertEqual(r["secret_paths_present"], [])
        for name in (
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "SSH_AUTH_SOCK",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "http_proxy",
            "https_proxy",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "no_proxy",
        ):
            self.assertNotIn(name, r["env"])
        # C3
        self.assertEqual(r["work_head"], self.pin)
        self.assertEqual((r["rustc"], r["cargo"]), (0, 0))
        self.assertEqual(r["corpora"], ["c.txt"])
        for f in (
            self.staging / "target" / "written-by-container",
            self.staging / "out" / "written-by-container",
        ):
            self.assertEqual(f.stat().st_uid, os.getuid())
        # C4
        for path, err in r["ro_writes"].items():
            self.assertIn(err, ("EROFS", "EACCES"), path)
        self.assertEqual((self.repo / ".git" / "config").read_bytes(), config_before)
        self.assertTrue(r["clone_git_writable"])  # the execution clone's own .git only
        self.assertTrue(r["cargo_home_writable"])  # the attempt's own CARGO_HOME

        # the clone shares no object file with the host checkout (hardlinks would let the
        # container rewrite the host's objects)
        def inodes(d):
            return {(f.stat().st_dev, f.stat().st_ino) for f in d.rglob("*") if f.is_file()}

        clone = inodes(self.staging / "src" / ".git" / "objects")
        self.assertTrue(clone)
        self.assertEqual(inodes(self.repo / ".git" / "objects") & clone, set())
        self.assertFalse((self.repo / ".git" / "housing-probe").exists())
        self.assertFalse((self.repo / "corpora" / "new").exists())
        # C5
        self.assertEqual(r["trusted_present"], [])
        # C6
        self.assertEqual(r["interfaces"], ["lo"])
        self.assertFalse(r["public_connect"])
        self.assertFalse(r["host_loopback_connect"])
        # C7
        self.assertEqual(set(r["caps"].values()), {"0000000000000000"})
        self.assertEqual(r["no_new_privs"], "1")
        self.assertEqual(r["uid"], os.getuid())
        self.assertFalse(r["setuid0"])
        self.assertNotEqual(r["mount_tmpfs"], 0)
        self.assertNotEqual(r["su_rc"], 0)
        self.assertEqual(r["pids_max"], str(PIDS))
        self.assertLess(r["fork_limit"]["spawned"], PIDS)
        self.assertEqual(r["fork_limit"]["error"], "EAGAIN")
        # C8 / C9
        self.assertEqual((r["memory_max"], r["swap_max"]), (str(MEMORY), "0"))
        self.assertTrue(r["cpu_max"].startswith("max"))
        self.assertEqual(r["affinity"], sorted(os.sched_getaffinity(0)))
        self.assertEqual(r["online"], Path("/sys/devices/system/cpu/online").read_text().strip())
        l3 = Path("/sys/devices/system/cpu/cpu0/cache/index3/shared_cpu_list")
        self.assertEqual(r["l3"], l3.read_text().strip() if l3.exists() else None)

    def test_c8_oom_contained(self):
        hog = "b = bytearray(%d)\nfor i in range(0, len(b), 4096):\n    b[i] = 1\n" % (
            MEMORY + (512 << 20)
        )
        p = self.housing("run", "--staging", self.staging, "--", "python3", "-c", hog)
        self.assertEqual(
            p.returncode, 137, p.stdout + p.stderr
        )  # OOM-killed inside, reported as a failure

    def test_c10_cleanup(self):
        unrelated = subprocess.Popen(["sleep", "600"])
        self.addCleanup(unrelated.kill)
        run = subprocess.Popen(
            [
                sys.executable,
                self.runner / "bench" / "podman" / "housing.py",
                "run",
                "--staging",
                self.staging,
                "--",
                "sleep",
                "600",
            ],
            env=self.env,
        )
        for _ in range(200):
            if sh("podman", "ps", "-q", f"--filter=label={LABEL}.role=run").stdout.strip():
                break
            time.sleep(0.1)
        run.send_signal(signal.SIGTERM)
        self.assertEqual(run.wait(timeout=60), 128 + signal.SIGTERM)
        self.assertEqual(
            sh("podman", "ps", "-a", "-q", f"--filter=label={LABEL}=1").stdout.strip(), ""
        )
        self.assertIsNone(unrelated.poll())
        t = self.housing("run", "--staging", self.staging, "--timeout", "2", "--", "sleep", "600")
        self.assertEqual(t.returncode, 124)
        self.assertEqual(
            sh("podman", "ps", "-a", "-q", f"--filter=label={LABEL}=1").stdout.strip(), ""
        )
        # an orphan from a killed waiter is removed by the next preparation; nothing else is
        spec = json.loads((self.staging / "spec.json").read_text())
        sh(
            "podman",
            "run",
            "-d",
            "--rm",
            f"--label={LABEL}=1",
            "--network=none",
            spec["image_id"],
            "sleep",
            "600",
            check=True,
        )
        p = self.housing(
            "prepare",
            "--repo",
            self.repo,
            "--recipe",
            "acceptance",
            "--pin",
            self.pin,
            "--runner",
            self.runner,
            "--staging",
            self.staging,
        )
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("removed 1 orphaned", p.stdout)
        self.assertIsNone(unrelated.poll())

    def test_c11_c12_refusals(self):
        args = (
            "prepare",
            "--repo",
            self.repo,
            "--recipe",
            "acceptance",
            "--pin",
            self.pin,
            "--runner",
            self.runner,
            "--staging",
            self.tmp / "state" / "mibz2" / "workstation" / "housing" / "refused",
        )
        base = self.config.read_text()
        cases = [
            ("memory = 0\n", 2),
            ("colour = red\n", 2),
            ("extra = /\n", 5),
            (f"extra = {Path.home()}\n", 5),
            (f"extra = {Path.home().parent}\n", 5),
            (f"extra = {self.tmp / 'state'}\n", 5),
            (f"extra = {Path.home() / '.ssh'}\n", 5),
            ("image = localhost/mibz2-housing:absent\n", 5),
        ]
        try:
            for extra, code in cases:
                self.config.write_text(base + extra)
                with self.subTest(extra=extra):
                    self.assertEqual(self.housing(*args).returncode, code)
            self.config.write_text(base)
            self.assertEqual(
                self.housing(
                    *args, env={**self.env, "WORKSTATION_PODMAN": "/nonexistent/podman"}
                ).returncode,
                5,
            )
        finally:
            self.config.write_text(base)
        self.assertFalse(
            (
                self.tmp / "state" / "mibz2" / "workstation" / "housing" / "refused" / "spec.json"
            ).exists()
        )


if __name__ == "__main__":
    unittest.main()
