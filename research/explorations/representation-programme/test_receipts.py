"""Adversarial fixture checks for evidence readback, with no workstation access."""

from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import receipts
from score import ARMS, EXACT, score


class Readback(unittest.TestCase):
    """Exercise archived scores independently of the runner."""

    def test_complete_and_refusals(self):
        """Reject incomplete attempts, mismatched pins, hashes and verdicts."""
        recipe = receipts.RECIPE
        pin, tip, commit = ("a" * 40, "b" * 40, "c" * 40)
        attempt = recipe + "/20261221T120000Z-" + pin[:12]
        table = ["round\tslot\tarm\tns"]
        for t in range(14):
            order = ARMS[t // 2 :] + ARMS[: t // 2]
            for slot, arm in enumerate(order if t % 2 == 0 else order[::-1]):
                table.append(f"{t}\t{slot}\t{arm}\t1")
        files = {"commit.txt": pin, "outcome.txt": "exit=0"}
        with TemporaryDirectory() as d:
            for b in ("default", "jcc32"):
                files[b + ".tsv"] = "\n".join(table)
                files[b + ".check"] = EXACT
            for name, text in files.items():
                (Path(d) / name).write_text(text)
            files["laws.json"] = json.dumps(score(Path(d)))
        base = {"attempt": attempt, "recipe": recipe, "pin": pin}
        events = {e: dict(base, event=e) for e in ("started", "ended", "evidence")}
        events["ended"]["exit"] = 0

        def read(*args):
            if args[0] == "ls-tree":
                return "".join(f"receipts/{attempt}/{e}.json\n" for e in events).encode()
            if args[0] == "merge-base":
                self.assertEqual(args[1:], ("--is-ancestor", commit, tip))
                return b""
            if args[1] == commit + ":bundle.tar.gz":
                return bundle.getvalue()
            return json.dumps(events[Path(args[1]).stem]).encode()

        def archive():
            out = BytesIO()
            with tarfile.open(fileobj=out, mode="w:gz") as tar:
                for name, value in files.items():
                    item = tarfile.TarInfo("run/" + name)
                    item.size = len(value.encode())
                    tar.addfile(item, BytesIO(value.encode()))
            events["evidence"].update(
                evidence_commit=commit,
                bundle="bundle.tar.gz",
                sha256=sha256(out.getvalue()).hexdigest(),
                size=len(out.getvalue()),
            )
            return out

        with patch.object(receipts, "git", read):
            bundle = archive()
            result = receipts.receipt(recipe, pin, tip)
            self.assertEqual(len(result["laws"]), 5)
            for field, value in [
                ("commit.txt", tip),
                ("outcome.txt", "exit=1"),
                ("laws.json", "{}"),
                ("default.check", "incomplete"),
            ]:
                old = files[field]
                files[field] = value
                bundle = archive()
                with self.assertRaises(ValueError):
                    receipts.receipt(recipe, pin, tip)
                files[field] = old
            bundle = archive()
            events["evidence"]["sha256"] = "0" * 64
            with self.assertRaises(ValueError):
                receipts.receipt(recipe, pin, tip)
            del events["ended"]
            with self.assertRaises(ValueError):
                receipts.receipt(recipe, pin, tip)
