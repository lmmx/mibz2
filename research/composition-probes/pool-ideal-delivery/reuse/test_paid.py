"""Check marker, lag and paired-collection invariants before measuring."""

import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import ledger
import paid
from paid import build, stage


def _fixture(out):
    bins = {"control": "1" * 64, "size": "2" * 64}
    plan = {
        "build": {
            "base": build.BASE,
            "patch": build.sha(stage.HERE / "size.patch"),
            "driver": build.sha(stage.HERE.parent / "main.rs"),
            "binaries": bins,
        },
        "git": {"head": "0" * 40, "dirty": False, "performance_fingerprint": build.PERFORMANCE},
        "inputs": paid.inputs(),
        "compressed": paid.COMPRESSED,
        "expected": paid.EXPECTED,
        "order": list(paid.order()),
    }
    (out / "plan.json").write_text(json.dumps(plan))
    (out / "collected.txt").write_text("complete\n")
    for kind in bins:
        check = {"rc": 0, "timed_out": False, "stdout": "checked 132 reader/error cases\n"}
        (out / f"stress-{kind}.json").write_text(json.dumps(check))
    rows = []
    for r, kind, api in paid.order():
        observed = {
            "requested_threads": 3,
            "workers": 2,
            "window": 8,
            "observed": api,
            "loans": 431 if api == "paid-lend" else 0,
            "termination": "success",
            "out": paid.OUT,
            "hash": paid.EXPECTED,
            "wall": 0.97 if kind == "size" else 1,
        }
        child = dict(
            stdout=json.dumps(observed),
            timed_out=False,
            rc=0,
            sys_s=0.1,
            user_s=0.9,
            maxrss_kib=100,
        )
        rows.append(dict(round=r, variant=kind, api=api, binary=bins[kind], child=child))
    return rows


class Audit(unittest.TestCase):
    """Exercise invalid rows as well as the two registered decision rules."""

    def test_markers(self):
        """Find 48-bit markers at all alignments, including end-of-file."""
        for off in range(8):
            prefix = "01" * 4 + "0" * off
            bits = prefix + f"{ledger.BLOCK_MAGIC:048b}" + "0" * (-off % 8)
            data = int(bits, 2).to_bytes(len(bits) // 8, "big")
            self.assertEqual(ledger.magics(data), [8 + off])
            self.assertEqual(ledger.magics(data[:-1]), [])

    def test_policy(self):
        """A single spare is sufficient for strict alternation with one outstanding ticket."""
        sizes = [0, ledger.FULL] * 10
        hints = [True, False] * 10
        self.assertEqual(ledger.account(sizes, 1, None)["potential_fill"], 10 * ledger.FULL)
        self.assertEqual(
            ledger.account(sizes, 1, hints),
            {"allocations": 2, "max_spares": 1, "potential_fill": ledger.FULL},
        )

    def test_pairs(self):
        """Check complete pair handling and invalid or relabeled processes."""
        with TemporaryDirectory() as tmp:
            out = Path(tmp)
            rows = _fixture(out)

            def run(cases):
                (out / "raw.jsonl").write_text("".join(json.dumps(row) + "\n" for row in cases))
                return paid.score(out)["recommend_comparison"]

            self.assertTrue(run(rows))
            for broken in (rows[:-1], rows[::-1], [rows[0]] + rows, rows + [rows[-1]]):
                with self.assertRaises(ValueError):
                    run(broken)
            for key, value in (("timed_out", True), ("rc", 1), ("maxrss_kib", 0)):
                with self.assertRaises(ValueError):
                    run([{**rows[0], "child": {**rows[0]["child"], key: value}}, *rows[1:]])
            for key, value in (("wall", 0), ("loans", -1), ("hash", "bad"), ("workers", 3)):
                child = rows[0]["child"]
                changed = {**json.loads(child["stdout"]), key: value}
                with self.assertRaises(ValueError):
                    run(
                        [
                            {**rows[0], "child": {**child, "stdout": json.dumps(changed)}},
                            *rows[1:],
                        ]
                    )
            for row in rows:
                if row["variant"] == "size":
                    row["child"]["maxrss_kib"] = 106
            self.assertFalse(run(rows))


if __name__ == "__main__":
    unittest.main()
