"""Contract tests only. Supply synthetic grids to the reader in memory.

No decoder, timing, network access, tag, Git write, runner or evidence submission.
The virtual attempt has an impossible timestamp. Its samples are constants, never
copied timings. The environment schema comes from the checked v5 archive. The six
build records come from a local smoke test. Neither source is dispatcher i9 data.
"""
from copy import deepcopy
from hashlib import sha256
import io
import json
from pathlib import Path
import tarfile
import unittest
from unittest.mock import patch

import readback as rb
from score import build, coop, HASH, measure

AUDIT = json.loads(Path(__file__).with_name("local-audit.json").read_bytes())
PIN = AUDIT["pin"]
PLAN = json.loads(build.PLAN.read_bytes())
REG = coop.registration_digest(PLAN)
SLUG = "00000000T000000Z-" + PIN[:12]
ATTEMPT = rb.RECIPE + "/" + SLUG


def encode(obj):
    return json.dumps(obj, separators=(",", ":"), allow_nan=False).encode()


def host_facts():
    ref = rb.git("rev-parse", "origin/evidence").decode().strip()
    event = rb.receipt(ref, rb.V5, rb.V5_HEAD, "evidence")
    raw = rb.git("show", event["evidence_commit"] + ":" + event["bundle"])
    if sha256(raw).hexdigest() != rb.V5_BUNDLE:
        raise ValueError("wrong v5 fixture")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        name = Path(event["bundle"]).name.removesuffix(".tar.gz") + "/batch-0000.json"
        row = json.load(tf.extractfile(name))
    machine = row["machine"]
    machine.update(files=PLAN["measure"]["files"], executables=PLAN["measure"]["builds"],
                   settle={"fixture": True})
    machine["env"]["post_mtf_build"] = AUDIT
    return dict(row["identity"], pin=PIN, registration=REG), machine


def grid():
    identity, machine = host_facts()
    for index in range(PLAN["batches"]):
        samples = []
        rounds = measure.batch_rounds(PLAN, index)
        for r, f, t, arm, pos in measure.expected_cells(PLAN, rounds):
            name = Path(f).stem
            strategy = arm.split("@")[0].split("_")[1]
            units = (dict(base=100, star=96, route=96) if name == "wikidata"
                     else dict(base=100, star=101, route=95))
            samples.append(dict(round=r, file=f, threads=t, arm=arm, position=pos,
                                hash=HASH[name], wall=units[strategy], cpu=200,
                                rss_kb=1000, termination="success", err=""))
        yield dict(index=index, identity=identity, machine=deepcopy(machine), samples=samples,
                   effort_seconds=42, active_started_at="TEST", active_ended_at="TEST")


def pack(stem, files):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz", compresslevel=1) as tf:
        for name, data in files.items():
            info = tarfile.TarInfo(stem + "/" + name)
            info.size = len(data)
            tf.addfile(info, io.BytesIO(data))
    return buf.getvalue()


def read(rows):
    """Rebuild all internal and external checksums even for the broken fixtures."""
    objects = {}

    def put(event, fields):
        objects[f"receipts/{ATTEMPT}/{event}.json"] = encode(dict(
            schema=1, event=event, repo="lmmx/mibz2", attempt=ATTEMPT, **fields))

    start = {k: PLAN[k] for k in ("purpose", "investigation", "batch_seconds",
                                  "budget_seconds", "investigation_budget_seconds", "batches")}
    put("started", dict(start, recipe=rb.RECIPE, pin=PIN, cooperative=True, started_at="TEST",
                        host="synthetic fixture for i9-10900K", args=[], roles=PLAN["roles"],
                        registration=REG))
    cumulative = {"plan.json": encode(PLAN), "identity.json": encode(rows[0]["identity"])}
    for i, row in enumerate(rows):
        event = f"batch-{i:04d}"
        stem = SLUG + "-" + event
        path = rb.RECIPE + "/" + stem + ".tar.gz"
        receipt = coop.batch_receipt(row, PLAN, ATTEMPT, 42)
        data = encode(row)
        files = {event + ".json": data, event + ".sha256": sha256(data).hexdigest().encode()}
        cumulative.update(files)
        if i + 1 == PLAN["batches"]:
            files = cumulative.copy()
        files["batch_receipt.json"] = encode(receipt)
        files["completeness.json"] = encode(coop.completeness(ATTEMPT, REG, i, PLAN["batches"]))
        objects[path] = pack(stem, files)
        receipt.pop("attempt")
        fields = dict(receipt, head=PIN, evidence_commit="d" * 40, bundle=path,
                      size=len(objects[path]), sha256=sha256(objects[path]).hexdigest())
        put(event, fields)
    put("evidence", dict(fields, batches=len(rows), roles=PLAN["roles"]))
    put("ended", dict(recipe=rb.RECIPE, pin=PIN, exit=0, outcome="passed",
                      started_at="TEST", ended_at="TEST"))
    git = rb.git

    def fixture_git(*args):
        if args == ("rev-parse", "origin/evidence"):
            return b"c" * 40
        if args == ("merge-base", "--is-ancestor", "d" * 40, "c" * 40):
            return b""
        if args == ("show", f"{PIN}:bench/cooperative/{rb.RECIPE}.json"):
            return git(*args)
        if args[0] != "show":
            raise AssertionError(args)
        return objects[args[1].split(":", 1)[1]]

    with patch.object(rb, "git", fixture_git):
        return rb.read(ATTEMPT, PIN)["result"]


class Contract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = list(grid())

    def test_retention(self):
        actual = read(self.rows)
        self.assertEqual((actual["verdict"], actual["samples"], actual["rounds"]),
                         ("PASS", 5184, 144))
        self.assertFalse(actual["clear"])
        self.assertTrue(actual["retained"] and actual["repaired"])
        self.assertEqual((actual["pin"], actual["registration"]), (PIN, REG))
        self.assertEqual(set(actual["cells"]), {"default", "jcc32"})
        for by_file in actual["cells"].values():
            for name, cell in by_file.items():
                self.assertAlmostEqual(cell["route_over_base"]["ratio"],
                                       .96 if name == "wikidata" else .95)

    def test_grid(self):
        for field, value, why in [
            ("hash", "bad", "output hashes differ"), ("wall", 0, "invalid wall"),
            ("termination", "error", "failed"), ("err", "fallback", "failed"),
            ("rss_kb", 0, "invalid RSS"),
        ]:
            with self.subTest(field=field):
                rows = deepcopy(self.rows)
                rows[2]["samples"][-1][field] = value
                with self.assertRaisesRegex(ValueError, why):
                    read(rows)
        for case, why in [
            ("swapped", "registered order"), ("missing", "registered order"),
            ("mixed", "regime env.post_mtf_build"), ("foreign hash", "output"),
            ("clock", "duplicate binary"), ("scanner", "d_base"), ("pin", "mixed arm identity"),
            ("effort", "budget exceeded"), ("machine", "wrong workstation"),
            ("feature", "d_route"), ("missing dispatch", "j_route"),
        ]:
            with self.subTest(case=case):
                rows = deepcopy(self.rows)
                samples = rows[2]["samples"]
                if case == "swapped":
                    samples[0], samples[1] = samples[1], samples[0]
                if case == "missing":
                    samples.pop()
                if case == "mixed":
                    rows[1]["machine"]["env"]["post_mtf_build"]["ab"] = "a" * 64
                if case == "effort":
                    rows[0]["effort_seconds"] = 1760
                for row in rows:
                    audit = row["machine"]["env"]["post_mtf_build"]
                    arms = audit["arms"]
                    if case == "machine":
                        row["machine"]["host"] = "other"
                    if case == "pin":
                        audit["pin"] = "f" * 40
                    if case == "clock":
                        arms["j_star"]["sha256"] = arms["d_star"]["sha256"]
                    if case == "scanner":
                        arms["d_base"]["details"]["sym:find_blocks_avx2_stride2"] = "absent"
                    if case == "feature":
                        arms["d_route"]["features"].remove(build.FEATURE)
                    if case == "missing dispatch":
                        del arms["j_route"]["function_disassembly_sha256_16"]["dispatch::try_sparse"]
                    if case == "foreign hash":
                        for s in row["samples"]:
                            if Path(s["file"]).stem == "records":
                                s["hash"] = "bad"
                with self.assertRaisesRegex(ValueError, why):
                    read(rows)

    def test_holds(self):
        for case in ("memory", "envelope", "guard", "confidence", "margin"):
            with self.subTest(case=case):
                rows = deepcopy(self.rows)
                for row in rows:
                    for s in row["samples"]:
                        if not s["arm"].startswith("j_route@"):
                            continue
                        name = Path(s["file"]).stem
                        if case == "memory" and name == "records" and s["round"] == 143:
                            s["rss_kb"] = 1101
                        if case == "envelope" and name == "text":
                            s["wall"] = 101.6
                        if case == "guard" and name == "runs":
                            s["wall"] = 100.1
                        if case == "margin" and name == "wikidata":
                            s["wall"] = 97
                        if case == "confidence" and name == "wikidata":
                            s["wall"] = 96 * (1.045 if s["round"] // 12 % 2 else 1 / 1.045)
                result = read(rows)
                self.assertEqual(result["verdict"], "HOLD")
                self.assertTrue(result["failures"])
                if case == "confidence":
                    contrast = result["cells"]["jcc32"]["wikidata"]["route_over_star"]
                    self.assertAlmostEqual(contrast["ratio"], 1)
                    self.assertLess(contrast["round_log_half"], 0.015)
                    self.assertGreater(contrast["cycle_log_half"], 0.015)
                    self.assertGreater(contrast["hi"], 1.015)

    def test_clear(self):
        rows = deepcopy(self.rows)
        for row in rows:
            for s in row["samples"]:
                if "_route@" in s["arm"]:
                    if Path(s["file"]).stem == "wikidata":
                        s["wall"] = 94
                    if Path(s["file"]).stem == "runs":
                        s["wall"] = 101
        result = read(rows)
        self.assertTrue(result["clear"] and not result["repaired"])
        self.assertEqual(result["verdict"], "PASS")


if __name__ == "__main__":
    unittest.main()
