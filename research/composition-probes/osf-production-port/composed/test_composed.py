"""The composed run's joint readout and advance rule on synthetic records."""

import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "pshl-flat-tour-i9"))
_spec = importlib.util.spec_from_file_location("osf_composed_physical", HERE / "physical.py")
C = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(C)  # sets the factorial's arms on the shared base module
import test_recipe as T  # noqa: E402

P = C.P


def scored(effect, rss=None, imc=None):
    """Score synthetic records for the factorial's arms; return the summary."""
    d = Path(tempfile.mkdtemp())
    (d / "host.json").write_text(json.dumps({"vm": False, "pin": "0" * 40, "model": "i9-10900K"}))
    recs = T.records(effect, rss=rss, imc=imc)
    (d / "records.jsonl").write_text("".join(json.dumps(x) + "\n" for x in recs))
    C.score(d)
    return json.loads((d / "summary.json").read_text())


class Joint(unittest.TestCase):
    """RELIEVES, NEUTRAL and COSTS, and what advances."""

    def test_arms_are_the_factorial(self):
        """The shared module scores exactly S, SI, OSF and OSFI."""
        self.assertEqual(P.ARMS, ["S", "SI", "SI2", "OSF", "OSFI", "OSFI2"])
        self.assertEqual(P.CANDIDATES, ["SI2", "OSF", "OSFI", "OSFI2"])

    def test_every_arm_but_the_baseline_has_a_verdict(self):
        """SI2 is scored per arm too (review 6321406965, D1)."""
        s = scored({"OSF": 0.86})
        self.assertEqual(set(s["verdicts"]), {"SI", "SI2", "OSF", "OSFI", "OSFI2"})

    def test_joint_relief_advances_osfi(self):
        """OSFI paid and lighter than OSF at equal wall: it advances."""
        s = scored({"OSF": 0.86, "OSFI": 0.86, "SI": 0.99}, rss={"OSFI": 0.85})
        self.assertEqual(s["verdicts"]["OSFI"], "PAID-WIN")
        self.assertEqual(s["joint"]["OSFI/OSF"]["verdict"], "RELIEVES")
        self.assertEqual(s["advance"], "OSFI")

    def test_no_relief_advances_osf(self):
        """Discovery adds wall and saves nothing: OSF advances."""
        s = scored({"OSF": 0.86, "OSFI": 0.90, "OSFI2": 0.92})
        self.assertEqual(s["joint"]["OSFI/OSF"]["verdict"], "COSTS")
        self.assertEqual(s["advance"], "OSF")

    def test_imc_relief_counts(self):
        """IMC bytes 5% lower at equal wall is relief too."""
        s = scored({"OSF": 0.86, "OSFI": 0.86}, imc={"OSFI": 0.9})
        self.assertEqual(s["joint"]["OSFI/OSF"]["verdict"], "RELIEVES")

    def test_2w_relief_with_a_wall_cost_does_not_advance(self):
        """OSFI2 lighter but slower than OSF (interval above 1.02): not relief; OSF advances."""
        s = scored({"OSF": 0.86, "OSFI": 0.88, "OSFI2": 0.90}, rss={"OSFI2": 0.85})
        self.assertNotEqual(s["joint"]["OSFI2/OSF"]["verdict"], "RELIEVES")
        self.assertEqual(s["advance"], "OSF")


if __name__ == "__main__":
    unittest.main()
