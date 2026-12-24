"""Validate the actual release archives and exercise ingest with a future tag pair."""

import copy
import hashlib
import io
import json
import shutil
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import bench_release_scaling as scaling
import record_release_x4 as x4


def rewrite_archive(archive, source, edits):
    """Change selected members and resign the fixture to exercise validation beyond the digest."""
    modified = io.BytesIO()
    with (
        tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as original,
        tarfile.open(fileobj=modified, mode="w:gz") as result,
    ):
        for member in original:
            data = original.extractfile(member).read()
            key = member.name.split("/", 1)[1]
            data = edits.get(key, lambda raw: raw)(data)
            member.size = len(data)
            result.addfile(member, io.BytesIO(data))
    payload = modified.getvalue()
    source["sidecar"] = source["evidence"]["sha256"] = hashlib.sha256(payload).hexdigest()
    source["evidence"]["size"] = len(payload)
    return payload


class ArchiveTest(unittest.TestCase):
    def setUp(self):
        self.records = sorted(x4.RECORDS.glob("*/source.json"))
        self.fixture = next(p for p in self.records if "20261217T022854Z" in p.parent.name)
        self.source = json.loads(self.fixture.read_text())
        self.archive = (self.fixture.parent / "evidence.tar.gz").read_bytes()

    def test_verified_medians_and_replicates(self):
        data = scaling.x4_data(x4.recorded())
        run = next(r for r in data["runs"] if r["id"] == self.fixture.parent.name)
        for t, speed in [(10, 5222.3), (20, 5226.8)]:
            p = run["cells"][t]["points"]["0.5.32"]
            self.assertAlmostEqual(p["mb"], speed, delta=0.1)
            self.assertAlmostEqual(p["mb"], 838.800784 / (p["ms"] / 1000))
            self.assertLess(p["range_ms"][0], p["ms"])
            self.assertGreater(p["range_ms"][1], p["ms"])
            self.assertEqual(p["samples"], 12)
            self.assertLess(run["cells"][t]["relative"][1], run["cells"][t]["relative"][0])
        group = next(g for g in data["groups"] if g["placement"] == "Unrestricted")
        self.assertEqual(group["series"]["0.5.31"][10]["runs"], 3)
        self.assertEqual(group["series"]["0.5.30"][10]["runs"], 2)
        self.assertEqual(set(group["series"]["0.5.30"]), {10, 20})
        pinned = next(g for g in data["groups"] if g["placement"] == "Pinned sweep")
        self.assertEqual(set(pinned["series"]["0.5.31"]), {4, 10, 20})

    def test_wrong_digest_candidates_and_receipts(self):
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            x4.validate(self.archive + b"?", self.source)
        for args in ("631ac4bf v0.5.31", "v0.5.32-rc.1 v0.5.31", "ready/foo v0.5.31"):
            with self.subTest(args=args), self.assertRaisesRegex(ValueError, "release tags"):
                source = copy.deepcopy(self.source)
                source["started"]["args"] = args
                x4.validate(self.archive, source)
        self.source["ended"]["exit"] = 1
        with self.assertRaisesRegex(ValueError, "unsuccessful"):
            x4.validate(self.archive, self.source)

    def test_invalid_samples(self):
        def rows_edit(mutate):
            def edit(raw):
                rows = [json.loads(line) for line in raw.splitlines()]
                mutate(rows)
                return b"\n".join(json.dumps(r).encode() for r in rows)

            return edit

        for reason, mutate in [
            ("missing paired", lambda rows: rows.pop()),
            ("duplicate row", lambda rows: rows.append(rows[0])),
            ("output", lambda rows: rows[-1].update(out=209700196)),
            ("affinity", lambda rows: rows[-1].update(cpus="0,1")),
            ("api_s", lambda rows: rows[-1].update(api_s=0)),
        ]:
            with self.subTest(reason=reason):
                source = copy.deepcopy(self.source)
                edit = rows_edit(mutate)
                payload = rewrite_archive(
                    self.archive, source, {"runs.jsonl": edit, "recorded/runs.jsonl": edit}
                )
                with self.assertRaisesRegex(ValueError, reason):
                    x4.validate(payload, source)

    def test_new_tag_ingest_idempotent_and_deduplicated(self):
        source = copy.deepcopy(self.source)
        evidence = source["evidence"]
        source["started"]["args"] = "v0.5.100 v0.5.31"

        def newer(raw):
            return raw.replace(b"0.5.32", b"0.5.100")

        archive = rewrite_archive(
            self.archive, source, {"recorded/meta.json": newer, "console.log": newer}
        )
        attempt = self.fixture.parent.name
        base = f"origin/evidence:receipts/{x4.RECIPE}/{attempt}"
        contents = {
            f"{base}/{event}.json": json.dumps(source[event]).encode()
            for event in ("started", "ended", "evidence")
        }
        origin = f"{evidence['evidence_commit']}:{evidence['bundle']}"
        contents[origin] = archive
        contents[origin + ".sha256"] = evidence["sha256"].encode()
        pin = source["started"]["pin"]
        commits = dict(zip(source["started"]["args"].split(), source["commits"], strict=True))
        refs = ",".join(f"{t}@{c}" for t, c in commits.items())
        contents[f"{pin}:bench/workstation-queue.txt"] = (
            f"{x4.RECIPE} master args=v0.5.100,v0.5.31 expect=90m refs={refs}\n"
        ).encode()
        for t, c in commits.items():
            contents[f"refs/tags/{t}^{{commit}}"] = c.encode()
            contents[f"{c}:Cargo.toml"] = f'[package]\nversion = "{t[1:]}"\n'.encode()

        def git(*args):
            if args[0] == "ls-tree":
                return attempt.encode()
            if args[0] == "merge-base":
                return b""
            return contents[args[-1]]

        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(x4, "git", git),
            patch.object(x4, "RECORDS", Path(temp)),
        ):
            self.assertEqual(x4.ingest("origin/evidence"), [])
            self.assertEqual(x4.ingest("origin/evidence"), [])
            shutil.copytree(Path(temp) / attempt, Path(temp) / "copied")
            data = scaling.x4_data(x4.recorded())
            self.assertEqual(len(data["runs"]), 1)
            self.assertIn("0.5.100", data["groups"][0]["series"])
            contents[f"{pin}:bench/workstation-queue.txt"] = b""
            self.assertIn("no matching released-tag pins", x4.ingest("origin/evidence")[0])


if __name__ == "__main__":
    unittest.main()
