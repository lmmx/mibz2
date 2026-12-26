"""Deterministic checks only. No invocation of an actual benchmark child."""

from __future__ import annotations

import copy
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import cache
import controller
import score
from assemble import HERE, REPO, read
from parity import decode, encode
from register import plan
from roles import (
    FILES,
    FROZEN,
    LABELS,
    OUTPUTS,
    WRAPPER,
    X1_NAME,
    X4,
    X4_NAME,
    X4_OUTPUT,
    check_role,
)


class Cache(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.pin = read("git", "rev-parse", "HEAD")
        self.base = self.root / "target/sq-i9" / self.pin
        self.wrapper = self.root / WRAPPER
        self.wrapper.parent.mkdir(parents=True)
        shutil.copy2(REPO / WRAPPER, self.wrapper)
        self.env = dict(
            os.environ,
            GIT_DIR=read("git", "rev-parse", "--absolute-git-dir"),
            GIT_WORK_TREE=str(self.root),
            AB_SHA256="0",
            AB_MACHINE_STATE="0",
        )
        # Only this temporary work tree contains a sample producer.
        self.assertEqual(
            self.root,
            Path(
                subprocess.check_output(
                    ["git", "rev-parse", "--show-toplevel"], env=self.env, cwd=self.root, text=True
                ).strip()
            ),
        )
        self.dir = self.base / "trial-D"
        self.dir.mkdir(parents=True)
        (self.dir / "parity.json").write_text("{}\n")
        self.ab = self.dir / "ab"
        self.good = dict(out=209700196, hash=OUTPUTS["wikidata"][1], sha256=None, err="")
        self.fake(self.good)

    def fake(self, record):
        self.ab.write_text(
            "#!/usr/bin/env bash\nset -eu\n"
            "[[ $# == 4 && $1 == child && $2 == mibz2-whole && $3 == 10 ]]\n"
            "echo '" + json.dumps(record) + "'\n"
        )
        self.ab.chmod(0o700)
        (self.dir / "manifest").write_text(cache.manifest(self.dir))

    def run_child(self, *args):
        return subprocess.run(
            [self.wrapper, *args], capture_output=True, cwd=self.root, env=self.env, text=True
        )

    def test_wrapper(self):
        good = ("child", "trial-D", "10", X1_NAME)
        v = self.run_child(*good)
        self.assertEqual(v.returncode, 0, v.stderr)
        self.assertEqual(json.loads(v.stdout), self.good)
        for v in (
            (),
            ("child",),
            ("child", "trial-D", "2", X1_NAME),
            (*good, "extra"),
            ("child", "bad", "10", X1_NAME),
            (*good[:3], "/other"),
        ):
            self.assertNotEqual(self.run_child(*v).returncode, 0)
        (self.dir / "parity.json").write_text("changed\n")
        self.assertNotEqual(self.run_child(*good).returncode, 0)
        self.fake(self.good)
        self.ab.write_text(self.ab.read_text() + "# changed\n")
        self.assertNotEqual(self.run_child(*good).returncode, 0)
        for kv in (dict(out=99), dict(err="bad CRC"), dict(sha256="wrong")):
            self.fake({**self.good, **kv})
            self.assertNotEqual(self.run_child(*good).returncode, 0)

    def test_join(self):
        for k in (X4_NAME, X1_NAME):
            (self.root / k).parent.mkdir(parents=True, exist_ok=True)
        (self.root / X4_NAME).write_text((X1_NAME + "\n") * 4)
        # A fixed-length stream placeholder. The fresh real join is checked
        # separately from this same-size replacement test.
        member = self.root / X1_NAME
        with member.open("wb") as f:
            f.truncate(11_854_933)
        with (
            patch.dict(cache.FILES, {X1_NAME: cache.digest(member)}),
            patch.object(cache, "X4", hashlib.sha256(bytes(47_419_732)).hexdigest()),
        ):
            a = cache.join(self.base, self.root)
            self.assertEqual(a, cache.join(self.base, self.root))
            self.fake({**self.good, "out": 838800784, "hash": OUTPUTS["wikidata-x4"][1]})
            cmd = ("child", "trial-D", "10", X4_NAME)
            self.assertEqual(self.run_child(*cmd).returncode, 0)
            a.chmod(0o600)
            with a.open("r+b") as f:
                f.write(b"X")
            self.assertNotEqual(self.run_child(*cmd).returncode, 0)
            with self.assertRaises(ValueError):
                cache.join(self.base, self.root)
            (self.root / X4_NAME).write_text(X1_NAME + "\n")
            with self.assertRaises(ValueError):
                cache.join(self.base, self.root)

    def test_before_settle(self):
        # Exercise the actual projection. The subprocess stand-in cannot
        # decode, read the clock, or open any hardware counters.
        called = []
        result = {
            "sha256": X4_OUTPUT,
            "hash": OUTPUTS["wikidata-x4"][1],
            "out": 838800784,
            "err": "",
            "instructions": None,
            "api_s": 123,
            "wall": 124,
        }
        joined = self.root / "joined"
        args = ["settle", "--seconds", "30", "--interval", "1"]

        def emit(call, env=None):
            called.append(call)
            if call[1:] == args:
                self.assertIsNone(env)
                return b'{"settled":true}'
            self.assertEqual(call, [self.ab, "child", "mibz2-whole", "10", joined])
            self.assertEqual((env["AB_SHA256"], env["AB_MACHINE_STATE"]), ("1", "1"))
            return json.dumps(result).encode()

        with (
            patch.object(controller, "executable", return_value=self.dir),
            patch.object(controller, "join", return_value=joined),
            patch.object(controller.subprocess, "check_output", side_effect=emit),
        ):
            summary = controller.preflight(self.base, {}, args)
            self.assertTrue(summary["settled"])
            self.assertEqual(len(called), 7)
            self.assertEqual(called[-1][1:], args)
            self.assertEqual(set(summary["sq_checks"]), set(LABELS))
            for c in summary["sq_checks"].values():
                self.assertNotIn("wall", c)
                self.assertNotIn("api_s", c)
            result["sha256"] = "0" * 64
            with self.assertRaises(ValueError):
                controller.preflight(self.base, {}, args)


class Evidence(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.frozen = score.load(FROZEN)
        cls.proof = score.load(HERE.parent / "results/f14/proof.json")
        cls.pin = "a" * 40
        cls.plan = plan("b" * 40, cls.frozen["design"])
        cls.reg = score.coop.registration_digest(cls.plan)

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.folder = Path(self.temp.name)
        self.identity = dict(
            pin=self.pin,
            hostname="fixture",
            host="fixture",
            machine="x86_64",
            kernel="fixture",
            affinity=list(range(20)),
            registration=self.reg,
        )
        self.save("identity", self.identity)
        self.save("plan", self.plan)
        self.save("roles", self.plan["roles"])
        self.complete = score.coop.completeness(
            score.RECIPE + "/20261227T000000Z-" + self.pin[:12], self.reg, 1, 2
        )
        self.save("completeness", self.complete)
        self.rows = []
        for b in range(2):
            inputs = self.plan["measure"]
            checks = {}
            for label, item in self.proof.items():
                v = 900 if label.startswith("trial") else 1000
                checks[label] = dict(
                    sha256=X4_OUTPUT,
                    out=838800784,
                    hash=OUTPUTS[score.FOCAL][1],
                    executable=item["executable"],
                    instructions=v,
                    perf_scope="user",
                    perf_times_ns={"instructions": [10, 10]},
                    perf_multiplexed=[],
                )
            env = dict(
                facts="ab env --facts/1",
                cpus_allowed=list(range(20)),
                cpus=20,
                sq_builds=dict(pin=self.pin, joined=X4, arms=copy.deepcopy(self.proof)),
            )
            info = {k: self.identity[k] for k in ("host", "machine", "kernel", "affinity")}
            info.update(
                files=FILES, executables=inputs["builds"], env=env, settle=dict(sq_checks=checks)
            )
            samples = []
            for cell in score.cm.expected_cells(self.plan, score.cm.batch_rounds(self.plan, b)):
                factor = 0.98 if cell[3].startswith("trial-") else 1.0
                raw = dict(
                    api_s=0.1 * factor,
                    read_s=0.01,
                    verify_s=0.04,
                    wall=0.16 * factor,
                    cpu=0.9,
                    rss_kb=100,
                    hash=OUTPUTS[Path(cell[1]).stem][1],
                    termination="success",
                    err="",
                )
                samples.append(score.cm.sample_of(raw, cell))
            self.rows.append(
                dict(
                    identity=self.identity,
                    index=b,
                    machine=info,
                    samples=samples,
                    effort_seconds=1.0,
                )
            )
            self.batch(b)

    def save(self, name, value):
        raw = json.dumps(value).encode()
        (self.folder / (name + ".json")).write_bytes(raw)
        return hashlib.sha256(raw).hexdigest()

    def batch(self, b=0):
        name = f"batch-{b:04d}"
        digest = self.save(name, self.rows[b])
        (self.folder / (name + ".sha256")).write_text(digest)

    def verify(self):
        return score.verify(self.folder, self.plan, self.pin, self.frozen)

    def test_verdict(self):
        data, counts = self.verify()
        v = score.evaluate(data, counts)
        self.assertEqual(v["verdict"], "both layouts faster")
        self.assertEqual(v["counter"], "lower in every check")
        for p in data[score.FOCAL]:
            p["trial-J"]["api_s"] = p["matched-J"]["api_s"]
        self.assertEqual(score.evaluate(data, counts)["verdict"], "one layout faster")
        for p in data[score.FOCAL]:
            p["trial-D"]["api_s"] = p["matched-D"]["api_s"]
        self.assertEqual(score.evaluate(data, counts)["verdict"], "unresolved")
        for p in data["wikidata"]:
            p["trial-D"]["api_s"] = 1.02 * p["matched-D"]["api_s"]
        self.assertEqual(score.evaluate(data, counts)["verdict"], "harm or guard conflict")

    def test_grid(self):
        samples = self.rows[0]["samples"]
        old = samples[0]
        for change in (
            dict(hash="bad"),
            dict(err="wrong"),
            dict(api_s=0),
            dict(verify_s=1),
            dict(wall=float("nan")),
            dict(threads=2),
            dict(last_byte_s=0.1),
            dict(termination="signal"),
            dict(arm=samples[1]["arm"]),
        ):
            samples[0] = {**old, **change}
            self.batch()
            with self.assertRaises(ValueError, msg=str(change)):
                self.verify()
        samples[0] = old
        samples.pop()
        self.batch()
        with self.assertRaises(ValueError):
            self.verify()

    def test_identity(self):
        self.save("completeness", {**self.complete, "completeness": "partial"})
        with self.assertRaises(ValueError):
            self.verify()
        self.save("completeness", self.complete)
        self.save("batch-0000", {})
        with self.assertRaises(ValueError):
            self.verify()
        self.batch()
        self.save("identity", {**self.identity, "pin": "f" * 40})
        with self.assertRaises(ValueError):
            self.verify()

    def test_machine_paths(self):
        role = "trial-J"
        rec = self.proof[role]
        for change in (
            dict(flags=""),
            dict(layout="D"),
            dict(executable="bad"),
            dict(arm="plain"),
            dict(digest="0" * 64),
            dict(lock="0" * 64),
        ):
            with self.assertRaises(ValueError):
                check_role(role, {**rec, **change}, self.frozen)
        for area in ("spelling", "crc", "producer", "seed"):
            v = decode(rec)
            if area == "spelling":
                v[area]["short"]["code"] = ["nop"] * v[area]["short"]["ops"]
            elif area == "crc":
                v[area][0]["multiply"] -= 1
            elif area == "producer":
                del v[area]["short"]
            else:
                v[area].clear()
            with self.assertRaises(ValueError):
                check_role(role, {**rec, **encode(v)}, self.frozen)
        env = self.rows[1]["machine"]["env"]
        env["sq_builds"]["arms"][role]["executable"] = "c" * 64
        self.rows[1]["machine"]["settle"]["sq_checks"][role]["executable"] = "c" * 64
        self.batch(1)
        with self.assertRaises(ValueError):
            self.verify()

    def test_preflight(self):
        checks = self.rows[0]["machine"]["settle"]["sq_checks"]
        checks["trial-D"]["perf_multiplexed"] = ["instructions"]
        self.batch()
        self.assertEqual(score.evaluate(*self.verify())["counter"], "unavailable")
        checks["trial-D"]["sha256"] = "0" * 64
        self.batch()
        with self.assertRaises(ValueError):
            self.verify()


if __name__ == "__main__":
    unittest.main()
