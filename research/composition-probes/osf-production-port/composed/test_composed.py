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
_spec.loader.exec_module(C)  # sets the 2x2 arms on the shared base module
import test_recipe as T  # noqa: E402

P = C.P


def scored(effect, rss=None, imc=None):
    """Score synthetic records for the 2x2 arms; return the summary."""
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
        self.assertEqual(P.ARMS, ["S", "SI", "OSF", "OSFI"])
        self.assertEqual((P.BASE, P.REFERENCE, P.CANDIDATES), ("S", "SI", ["OSF", "OSFI"]))

    def test_joint_relief_advances_osfi(self):
        """OSFI paid and lighter than OSF at equal wall: it advances."""
        s = scored({"OSF": 0.86, "OSFI": 0.86, "SI": 0.99}, rss={"OSFI": 0.85})
        self.assertEqual(s["verdicts"]["OSFI"], "PAID-WIN")
        self.assertEqual(s["joint"]["OSFI/OSF"]["verdict"], "RELIEVES")
        self.assertEqual(s["advance"], "OSFI")

    def test_no_relief_advances_osf(self):
        """Discovery adds wall and saves nothing: OSF advances."""
        s = scored({"OSF": 0.86, "OSFI": 0.90})
        self.assertEqual(s["joint"]["OSFI/OSF"]["verdict"], "COSTS")
        self.assertEqual(s["advance"], "OSF")

    def test_imc_relief_counts(self):
        """IMC bytes 5% lower at equal wall is relief too."""
        s = scored({"OSF": 0.86, "OSFI": 0.86}, imc={"OSFI": 0.9})
        self.assertEqual(s["joint"]["OSFI/OSF"]["verdict"], "RELIEVES")


if __name__ == "__main__":
    unittest.main()
