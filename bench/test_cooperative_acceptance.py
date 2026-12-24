"""The cooperative lifecycle end to end, hermetically (bench/cooperative/LIFECYCLE.md section 9).

The real runner (run-queue.sh), waiter (await-submit.sh), batch driver (cooperative.py),
bundling, submission and receipts run against a scratch origin with an evidence branch. Only the
measurement is a fixture (COOP_MEASURE_MODULE), so nothing is timed and no decoder is built.

Two investigations register schema-2 plans: a three-batch comparison (explore--coop-long,
comparative-development) and a one-batch experiment (explore--coop-short, mechanism). The
comparison archives its first batch and yields to the shorter experiment; the runner is killed
while the shorter one runs,
and a new runner resumes the same attempt from its marker. Then every reader agrees: receipts
give final evidence for both exact pins, continuations recognise them without archive discovery
(partial progress never did), the frontier ledger counts them as evidence, investigation budgets
are charged once per batch, dispositions follow the registered purposes, a subsequent variant of
the comparison is admitted against the remaining investigation budget, and a finding citing the
receipts circulates through research conditions. This is the hermetic acceptance; it is not the
physical demonstration.

    python3 bench/test_cooperative_acceptance.py
"""

import datetime as dt
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
TOOLS = ROOT / "frontier" / "tools"
SCRIPTS = (
    "run-queue.sh",
    "await-submit.sh",
    "submit.sh",
    "bundle.sh",
    "receipt.sh",
    "cooperative.py",
)
LONG, SHORT = "bench-coop-long", "bench-coop-short"
INV_LONG, INV_SHORT = "explore--coop-long", "explore--coop-short"

# The measurement fixture: one balanced round per batch over the plan's arms. It logs each batch,
# and while the shorter experiment measures it kills the runner (SIGKILL, once): the batch's own
# waiter and driver carry on, as they would if the runner died on the workstation.
FIXTURE = r"""
import json, os, signal

def _log(plan, index):
    with open(os.environ["ACCEPT_LOG"], "a") as f:
        f.write(f"{plan['investigation']}:{index}\n")

def _kill_runner():
    flag = os.environ["ACCEPT_KILLED"]
    if os.path.exists(flag):
        return
    pid = os.getppid()
    while pid > 1:
        cmd = open(f"/proc/{pid}/cmdline", "rb").read().replace(b"\0", b" ")
        if b"/run-queue." in cmd:
            open(flag, "w").write(str(pid))
            os.kill(pid, signal.SIGKILL)
            return
        pid = int(open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[1])

def measure_batch(plan, index, remaining_seconds):
    _log(plan, index)
    if plan["investigation"].endswith("--coop-short"):
        _kill_runner()
    rounds, arms = plan["rounds_per_batch"], plan["measure"]["arms"]
    samples = []
    for r in range(rounds):
        g = index * rounds + r
        order = arms if g % 2 == 0 else list(reversed(arms))
        for p, arm in enumerate(order):
            samples.append({"round": g, "position": p, "arm": arm, "threads": 4,
                            "file": "corpus", "wall": 1.0 + (0.1 if arm == "workers" else 0),
                            "cpu": 1.0, "rss_kb": 1024, "hash": "h"})
    return {"samples": samples, "machine": {"governor": "performance"}}

def verify_grid(plan, batches):
    got = [s["round"] for b in batches for s in b["samples"]]
    n = len(plan["measure"]["arms"])
    want = [g for g in range(plan["batches"] * plan["rounds_per_batch"]) for _ in range(n)]
    if got != want:
        raise ValueError("incomplete or reordered global grid")
"""


def git(cwd, *args, env=None):
    return subprocess.run(
        ["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True
    ).stdout.strip()


def load(name, path):
    mod = sys.modules.get(name)
    if mod is None:
        spec = importlib.util.spec_from_file_location(name, path)
        mod = importlib.util.module_from_spec(spec)
        sys.modules[name] = mod
        spec.loader.exec_module(mod)
    return mod


def plan(investigation, purpose, batches, candidate, **over):
    p = {
        "schema": 2,
        "investigation": investigation,
        "purpose": purpose,
        "batches": batches,
        "rounds_per_batch": 1,
        "warmups": 1,
        "batch_seconds": 300,
        "budget_seconds": 300 * batches,
        "investigation_budget_seconds": 3600,
        "roles": {"candidate": candidate},
        "measure": {"arms": ["mibz2", "workers"]},
    }
    p.update(over)
    return p


class Acceptance(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.lc = load("experiment_lifecycle", TOOLS / "experiment_lifecycle.py")
        cls.wr = load("workstation_receipts", TOOLS / "workstation_receipts.py")
        cls.cont = load("continuation_under_acceptance", TOOLS / "continuation.py")
        cls.fr = load("frontier_under_acceptance", TOOLS / "frontier.py")
        cls.conditions = load("conditions_under_acceptance", TOOLS / "research_conditions.py")

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        state, config, fake = self.tmp / "state", self.tmp / "config", self.tmp / "bin"
        for d in (state / "workstation", config, fake, self.tmp / "home"):
            d.mkdir(parents=True)
        (self.tmp / "measure.py").write_text(FIXTURE)
        self.log, self.killed = self.tmp / "batches.log", self.tmp / "killed"
        self.env = {
            **os.environ,
            "HOME": str(self.tmp / "home"),
            "XDG_STATE_HOME": str(state),
            "XDG_CONFIG_HOME": str(config),
            "AWAIT_SUBMIT_NOTICES": "1",
            "COOP_MEASURE_MODULE": str(self.tmp / "measure.py"),
            "ACCEPT_LOG": str(self.log),
            "ACCEPT_KILLED": str(self.killed),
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
        ):
            self.env.pop(k, None)
        self.origin = self.tmp / "lmmx" / "mibz2.git"
        self.origin.parent.mkdir()
        git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.dev = self.tmp / "dev"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.dev), env=self.env)
        (self.dev / "bench" / "cooperative").mkdir(parents=True)
        (self.dev / "frontier" / "tools").mkdir(parents=True)
        for f in SCRIPTS:
            shutil.copy(HERE / f, self.dev / "bench" / f)
        shutil.copy(TOOLS / "experiment_lifecycle.py", self.dev / "frontier" / "tools")
        (self.dev / ".gitignore").write_text("target/\n__pycache__/\n")
        self.variant = self.commit("the implementation under comparison")
        self.ws = self.tmp / "workstation" / "mibz2"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.ws), env=self.env)

    def commit(self, msg):
        git(self.dev, "add", "-A", env=self.env)
        git(self.dev, "commit", "-q", "--allow-empty", "-m", msg, env=self.env)
        git(self.dev, "push", "-q", "origin", "HEAD:master", env=self.env)
        return git(self.dev, "rev-parse", "HEAD", env=self.env)

    def register(self, plans, queue):
        for recipe, p in plans.items():
            (self.dev / "bench" / "cooperative" / f"{recipe}.json").write_text(json.dumps(p))
        lines = ["# repo: lmmx/mibz2", "# receipts: evidence"] + [
            f"{r}  master  {r}" for r in queue
        ]
        (self.dev / "bench" / "workstation-queue.txt").write_text("\n".join(lines) + "\n")
        pin = self.commit("register")
        for recipe in plans:
            git(self.dev, "tag", "-f", f"ready/{recipe}", pin, env=self.env)
            git(self.dev, "push", "-q", "-f", "origin", f"refs/tags/ready/{recipe}", env=self.env)
        return pin

    def runner(self):
        return subprocess.run(
            ["bash", str(HERE / "run-queue.sh"), "--no-suspend", "--repo", str(self.ws)],
            cwd=self.tmp,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=600,
        )

    def batches(self):
        return self.log.read_text().split() if self.log.exists() else []

    def attempts(self):
        git(
            self.dev,
            "fetch",
            "-q",
            "origin",
            "+refs/heads/evidence:refs/remotes/origin/evidence",
            env=self.env,
        )
        attempts, err = self.wr.read(cwd=str(self.dev), days=None)
        self.assertIsNone(err)
        return attempts

    def state(self, attempts, recipe, pin):
        now = dt.datetime.now(dt.timezone.utc)
        return self.lc.evidence_state(attempts, recipe, pin, now)

    def probe(self, attempts, recipe, pin):
        def no_archive(recipe):
            raise AssertionError("archive discovery is not needed")

        dep = ("evidence", {"recipe": recipe, "sha": pin})
        return self.cont.evidence_probe_from(no_archive, lambda: attempts)(dep)

    def test_two_investigations_yield_restart_evidence_and_circulation(self):
        pin = self.register(
            {
                LONG: plan(INV_LONG, "comparative-development", 3, self.variant),
                SHORT: plan(INV_SHORT, "mechanism", 1, self.variant),
            },
            [LONG, SHORT],
        )

        # 1. The comparison is admitted, archives its first batch and yields to the shorter
        #    experiment; the runner dies while that experiment measures.
        first = self.runner()
        self.assertTrue(self.killed.exists(), first.stdout + first.stderr)
        self.assertEqual(self.batches(), [f"{INV_LONG}:0", f"{INV_SHORT}:0"])
        mid = self.attempts()
        state, attempt, _ = self.state(mid, LONG, pin)
        self.assertEqual(state, "yielded")
        # partial evidence never satisfies a final-evidence continuation
        self.assertEqual(self.probe(mid, LONG, pin).state, "waiting")
        self.assertEqual(self.state(mid, SHORT, pin)[0], "complete")
        self.assertEqual(self.probe(mid, SHORT, pin).state, "ready")
        spent_mid = self.lc.investigation_spend(mid, INV_LONG)

        # 2. A new runner rebuilds the pending attempt from its marker and finishes it: the same
        #    attempt, no repeated batch, no second start.
        second = self.runner()
        self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
        self.assertIn(f"resuming pending cooperative attempt {LONG}", second.stdout)
        self.assertEqual(self.batches()[2:], [f"{INV_LONG}:1", f"{INV_LONG}:2"])
        done = self.attempts()
        self.assertEqual(sorted(a for a in done if a.startswith(LONG + "/")), [attempt])
        state, again, evd = self.state(done, LONG, pin)
        self.assertEqual((state, again), ("complete", attempt))
        self.assertEqual(evd["completeness"], "final")
        events = done[attempt]
        self.assertEqual(
            sorted(k for k in events if k.startswith("batch-")),
            ["batch-0000", "batch-0001", "batch-0002"],
        )
        self.assertEqual(events["ended"]["exit"], 0)

        # 3. Continuations recognise both exact pins without archive discovery; a baseline or
        #    another pin is never this evidence.
        for recipe in (LONG, SHORT):
            self.assertEqual(self.probe(done, recipe, pin).state, "ready")
        self.assertNotEqual(self.probe(done, LONG, "f" * 40).state, "ready")

        # 4. Budgets: each batch charged once across the restart, within the registered budgets.
        spent = self.lc.investigation_spend(done, INV_LONG)
        per_batch = [float(events[f"batch-{i:04d}"]["effort_seconds"]) for i in range(3)]
        self.assertAlmostEqual(spent, sum(per_batch))
        self.assertGreater(spent, spent_mid)
        self.assertLessEqual(spent, 900)
        self.assertGreater(self.lc.investigation_spend(done, INV_SHORT), 0)

        # 5. The frontier reads the same: both pins evidenced, nothing consumed, and each result
        #    returns where its registered purpose says (no C6 adoption implied).
        qs = {
            "entries": [(r, "master", r) for r in (LONG, SHORT)],
            "ready_tags": {LONG: pin, SHORT: pin},
            "hold_tags": set(),
            "ev_sha": "0" * 40,
            "tree_files": set(),
            "bundles_by_dir": {},
            "bundle_cache": {},
            "attempts": done,
            "state": "starved",
        }
        led = self.fr.workstation_ledger(qs)
        self.assertEqual(sorted(led["evidenced"]), [(LONG, pin), (SHORT, pin)])
        self.assertEqual((led["outstanding"], led["consumed"]), ([], []))
        self.assertEqual(
            self.fr._registered_purpose(qs, LONG, pin), ("comparative-development", INV_LONG)
        )
        self.assertEqual(
            self.lc.disposition("comparative-development"),
            "select or refine the next variant within the investigation",
        )
        self.assertEqual(
            self.lc.disposition("mechanism"), "update understanding within the investigation"
        )

        # 6. An evidence-informed variant of the comparison: a new registration (a new
        #    experiment) admitted against what the investigation has left, and run to evidence.
        variant = plan(
            INV_LONG,
            "comparative-development",
            1,
            pin,
            investigation_budget_seconds=spent + 300,
            note="refined after the first result",
        )
        self.assertEqual(self.lc.validate_registration(variant), [])
        self.assertNotEqual(
            self.lc.registration_digest(variant),
            self.lc.registration_digest(plan(INV_LONG, "comparative-development", 3, self.variant)),
        )
        self.assertLessEqual(
            spent + variant["budget_seconds"], variant["investigation_budget_seconds"]
        )
        over = dict(variant, investigation_budget_seconds=spent + 299)
        self.assertGreater(spent + over["budget_seconds"], over["investigation_budget_seconds"])
        pin2 = self.register({LONG + "-v2": variant}, [LONG, SHORT, LONG + "-v2"])
        third = self.runner()
        self.assertEqual(third.returncode, 0, third.stdout + third.stderr)
        final = self.attempts()
        self.assertEqual(self.state(final, LONG + "-v2", pin2)[0], "complete")
        self.assertEqual(self.probe(final, LONG + "-v2", pin2).state, "ready")
        self.assertEqual(self.batches()[-1], f"{INV_LONG}:0")
        self.assertEqual(self.state(final, LONG, pin)[1], attempt)  # history unchanged

        # 7. The other result circulates through research conditions with its receipts as
        #    provenance; raw timings are not promoted.
        short_attempt = self.state(final, SHORT, pin)[1]
        rows, errs = self.conditions.parse_findings(
            f"observation\tthe mechanism probe returned its complete grid\t"
            f"receipts/{short_attempt}/evidence.json\tfixture measurement\n"
            "observation\t1.1 s\t\t\n"
        )
        self.assertEqual(errs, [])
        found, raw = self.conditions.circulating(
            [(INV_SHORT, f"{pin[:12]}:findings.tsv", True, rows)]
        )
        self.assertIn(f"physical, receipts of {short_attempt}", found["standing"])
        self.assertTrue(raw["standing"].startswith("conjecture"))


if __name__ == "__main__":
    unittest.main()
