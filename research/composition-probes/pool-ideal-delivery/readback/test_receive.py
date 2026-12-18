"""Synthetic receipt and archive tests for exact-pin readback."""

from __future__ import annotations

import hashlib
import io
import json
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import receive

TIP = "1" * 40
COMMIT = "2" * 40
ATTEMPT = receive.RECIPE + "/20261215T105500Z-" + receive.PIN[:12]
RUN = receive.OUTPUT + "/run-20261215T105501Z"


def _archive(*, repeat=False, link=False):
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode="w:gz") as archive:
        for name in [*sorted(receive.FILES), *(["commit.txt"] if repeat else [])]:
            member = tarfile.TarInfo(f"{Path(RUN).name}/{name}")
            if link and name == "commit.txt":
                member.type = tarfile.SYMTYPE
                member.linkname = "/outside"
                archive.addfile(member)
            else:
                member.size = 3
                archive.addfile(member, io.BytesIO(b"ABC"))
    return stream.getvalue()


def _records():
    common = {"schema": 1, "attempt": ATTEMPT, "repo": "lmmx/mibz2"}
    at = "2026-12-15T10:55:00Z"
    ticket = {"pin": receive.PIN, "recipe": receive.RECIPE, "started_at": at}
    start = {
        **common,
        **ticket,
        "event": "started",
        "branch": receive.CANDIDATE,
        "args": "",
        "host": "Intel i9-10900K",
        "expect_seconds": 1800,
    }
    end = {**common, **ticket, "event": "ended", "exit": 0, "outcome": "passed"}
    evidence = {
        **common,
        "event": "evidence",
        "run": RUN,
        "bundle": RUN + ".tar.gz",
        "evidence_commit": COMMIT,
        "sha256": "3" * 64,
    }
    return {f"receipts/{ATTEMPT}/{o['event']}.json": o for o in (start, end, evidence)}


class Audit(unittest.TestCase):
    """Fail closed for mixed attempts, digests and unsafe archive entries."""

    def test_immutable_events(self):
        """Receipt parsing accepts one matching run and rejects an earlier attempt."""
        records = _records()

        def fake(*args):
            if args[0] == "ls-tree":
                return "\n".join(records).encode()
            return json.dumps(records[args[-1].split(":")[1]]).encode()

        with patch.object(receive, "git", fake):
            self.assertEqual(receive.receipt(TIP)["evidence_commit"], COMMIT)
            records[f"receipts/{ATTEMPT}/ended.json"]["exit"] = 1
            with self.assertRaises(ValueError):
                receive.receipt(TIP)
            records = _records()
            records[f"receipts/{ATTEMPT}/started.json"]["pin"] = "0" * 40
            with self.assertRaises(ValueError):
                receive.receipt(TIP)
            records = _records()
            records["receipts/old/started.json"] = {}
            with self.assertRaises(ValueError):
                receive.receipt(TIP)

    def test_failed_attempt(self):
        """A failed wrapper can be inspected but cannot enter successful readback."""
        records = _records()

        def fake(*args):
            if args[0] == "ls-tree":
                return "\n".join(records).encode()
            return json.dumps(records[args[-1].split(":")[1]]).encode()

        with patch.object(receive, "git", fake):
            with self.assertRaises(ValueError):
                receive.receipt(TIP, failed=True)
            records[f"receipts/{ATTEMPT}/ended.json"].update(exit=1, outcome="failed")
            proof = receive.receipt(TIP, failed=True)
            self.assertEqual(proof["evidence_commit"], COMMIT)
            with self.assertRaises(ValueError):
                receive.receipt(TIP)
            records[f"receipts/{ATTEMPT}/ended.json"].update(exit=True)
            with self.assertRaises(ValueError):
                receive.receipt(TIP, failed=True)

    def test_failure_report(self):
        """Only the measured archive's pin and recorded outcome permit inspection."""
        proof = _records()[f"receipts/{ATTEMPT}/evidence.json"]
        proof.update(outcome="VOID clock spread")
        stream = io.BytesIO()
        entries = {
            "outcome.txt": proof["outcome"].encode(),
            "commit.txt": receive.PIN.encode(),
            "toolchain.txt": b"rustc 1.99.1",
            "cell/raw_runs.jsonl": b"partial row\npartial row\n",
        }
        with tarfile.open(fileobj=stream, mode="w:gz") as archive:
            for name, data in entries.items():
                info = tarfile.TarInfo(f"{Path(RUN).name}/{name}")
                info.size = len(data)
                archive.addfile(info, io.BytesIO(data))
        with tempfile.TemporaryDirectory() as dest, self.assertRaises(ValueError):
            receive.extract(stream.getvalue(), RUN, Path(dest))
        with tempfile.TemporaryDirectory() as dest:
            run = Path(dest)
            receive.extract(stream.getvalue(), RUN, run, failed=True)
            report = receive.failure_report(run, proof, TIP)
            self.assertEqual(report["raw_lines"], 2)
            self.assertNotIn("score", report)
            with self.assertRaises(ValueError):
                receive.failure_report(run, {**proof, "outcome": "changed"}, TIP)
            (run / "commit.txt").write_text("0" * 40)
            with self.assertRaises(ValueError):
                receive.failure_report(run, proof, TIP)

    def test_digest(self):
        """Verify both independent copies of the archive digest."""
        blob = _archive()
        expected = hashlib.sha256(blob).hexdigest()
        proof = _records()[f"receipts/{ATTEMPT}/evidence.json"]
        proof.update(sha256=expected, size=len(blob))
        sidecar = f"{expected}  {Path(RUN).name}.tar.gz\n".encode()
        for checksum, size, valid in (
            (sidecar, len(blob), True),
            (b"invalid", len(blob), False),
            (sidecar, len(blob) + 1, False),
        ):
            with patch.object(receive, "git", side_effect=[b"", blob, checksum]):
                if valid:
                    self.assertEqual(receive.bundle(TIP, proof), blob)
                else:
                    with self.assertRaises(ValueError):
                        receive.bundle(TIP, {**proof, "size": size})

    def test_members(self):
        """Require singleton regular input files."""
        with tempfile.TemporaryDirectory() as dest:
            receive.extract(_archive(), RUN, Path(dest))
            self.assertEqual((Path(dest) / "cell/plan.json").read_bytes(), b"ABC")
        for invalid in (_archive(repeat=True), _archive(link=True)):
            with tempfile.TemporaryDirectory() as dest, self.assertRaises(ValueError):
                receive.extract(invalid, RUN, Path(dest))


if __name__ == "__main__":
    unittest.main()
