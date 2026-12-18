"""The December 15 evidence may not qualify a different or unmeasured arm."""
import tempfile
import unittest
from pathlib import Path

from admission import audit, pairs


class TestAdmission(unittest.TestCase):
    def test_known_misses(self):
        evidence = list(audit("full_wide"))
        self.assertIn(("guard_random_pool2", "cpu", "1.052391 > 1.02"), evidence)
        self.assertIn(("guard_text_pool2", "rss", "1.030508 > 1.02"), evidence)
        self.assertIn(("whole_2t_x4", "pairs", "0 < 6"), evidence)
        self.assertIn(("pool_read_2w_x4", "pairs", "0 < 6"), evidence)
        self.assertNotIn("pool_mem_2w_x4", {a for a, _, _ in evidence})

    def test_distinct_arm(self):
        evidence = list(audit("ber_wide"))
        self.assertEqual(len(evidence), 14)
        self.assertTrue(all(v.startswith("0 < ") for _, _, v in evidence))

    def test_invalid_pairs(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "input.tsv"
            header = "round\tarm\tcpu_ms\trss_kib\tbytes\thash\n"
            base = "0\tstock\t1\t2\t3\ta\n"
            arm = "0\tarm\t1\t2\t3\ta\n"
            for fault in (arm * 2, arm.replace("0", "1"), arm.replace("3", "4"),
                          arm.replace("1", "nan"), arm.replace("2", "-1")):
                p.write_text(header + base + fault)
                with self.assertRaises(ValueError):
                    pairs(p, "arm")


if __name__ == "__main__":
    unittest.main()
