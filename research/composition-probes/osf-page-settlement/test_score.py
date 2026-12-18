"""Check the preregistered branches and rejection of damaged evidence."""

import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import score


def pairs(earn=0.97, local=0.93, whole=0.98):
    return [
        {a: {"api_s": v, "wall": v + 0.03, "rss_kb": 10000}
         for a, v in zip(("stock", "base", "whole", "local", "earn"),
                         (1, 1, whole, local, earn))}
        for _ in range(20)
    ]


class Checkpoint(unittest.TestCase):
    def test_rule(self):
        self.assertEqual(score.decision(pairs()), "DEVELOP-PAID")
        self.assertEqual(score.decision(pairs(1)), "PLACEMENT-WITH-HINTS")
        self.assertEqual(score.decision(pairs(1, 0.98)), "RETIRE-PLACEMENT")
        self.assertEqual(score.decision(pairs(1, 1.01, 1.05)), "UNRESOLVED")
        p = pairs()
        for row in p:
            row["earn"]["rss_kb"] = 12500
        self.assertEqual(score.decision(p), "MEMORY-CONFLICT")
        for row in p:
            row["earn"]["wall"] = 1.10
        self.assertEqual(score.decision(p), "WALL-CONFLICT")
        self.assertAlmostEqual(score.ratios(p, "api_s")["interaction"][0], 0.97 * 0.98 / 0.93)

    def test_evidence(self):
        # Mock only the cooperative verifier (checksums, immutable grid, budgets).
        plan = json.loads(score.REG.read_text())
        score.coop.validate(plan)
        self.assertEqual(score.cm.validate_measure(plan), [])
        pin = "1" * 40
        ident = {"pin": pin, "registration": score.coop.registration_digest(plan)}
        last = score.coop.completeness(score.RECIPE + "/test", ident["registration"], 1, 2)
        m = plan["measure"]
        sample = {"hash": score.EXPECTED, "termination": "success", "api_s": 0.15,
                  "read_s": 0.01, "last_byte_s": 0.159, "wall": 0.17, "cpu": 1, "rss_kb": 10000}
        machine = {"files": m["files"], "executables": {m["ab"]: "4" * 64, **m["builds"]}}
        records = [{"machine": machine, "effort_seconds": 100,
                    "samples": [dict(sample, arm=a, round=r)
                                for r in range(10) for a in m["arms"]]} for _ in range(2)]
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            for key, data in (("plan", plan), ("identity", ident), ("roles", plan["roles"]),
                              ("completeness", last)):
                (root / (key + ".json")).write_text(json.dumps(data))
            with patch.object(score.coop, "verify", return_value=records):
                self.assertEqual(len(score.verify(root, plan, pin)), 20)
                with self.assertRaises(ValueError):
                    score.verify(root, plan, "2" * 40)
            for replacement in [{"api_s": -1}, {"wall": 0.1}, {"termination": "error"},
                                {"hash": "bad"}, {"last_byte_s": 0.165}]:
                bad = copy.deepcopy(records)
                bad[1]["samples"][0].update(replacement)
                with patch.object(score.coop, "verify", return_value=bad):
                    with self.assertRaises(ValueError):
                        score.verify(root, plan, pin)


if __name__ == "__main__":
    unittest.main()
