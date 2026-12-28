import unittest
from derive import Term
from .derive_pair import run, script
from .subject import MIRRORS, POOL, PROBES, Question


class Proof(unittest.TestCase):
    def test_two_producers(self):
        for q in POOL + MIRRORS + PROBES:
            for route in ("join", "substitute"):
                steps = run(script(route)[:6], q)["steps"]
                self.assertEqual(set(steps[4 if q.shared else 5]["answer"]), q.hits)
        for q, changed in [(Question(), True), (PROBES[0], False)]:
            a, b = (run(script(r), q)["steps"] for r in ("join", "substitute"))
            self.assertEqual([s["answer"] for s in a], [s["answer"] for s in b])
            self.assertNotEqual(a[4]["witness"], b[4]["witness"])
            self.assertEqual(a[-1]["answer"], changed)

    def test_a_miss_needs_its_own_evidence(self):
        terms = script()[:6] + [("miss", Term("miss", ("apart",)))]
        self.assertEqual(run(terms)["steps"][-1]["answer"], (0, 0))
        with self.assertRaisesRegex(ValueError, "every permitted"):
            run(script()[:6] + [("miss", Term("miss", ("together",)))], Question("copy"))
        with self.assertRaisesRegex(ValueError, "unlicensed"):
            run(script()[:6] + [("r", Term("default", ("two",))), ("m", Term("miss", ("r",)))])

    def test_denials(self):
        for bad in [Term("exclude", ("quick",)), Term("exclude", ("apart",)),
                    Term("exhibit", ("together",)), Term("miss", ("yes",)),
                    Term("require distinction", ("no", "yes")), Term("why faster"),
                    Term("join", ("names", "unseen")), Term("shared", row=2)]:
            with self.assertRaises(ValueError, msg=bad):
                run(script() + [("bad", bad)])
        with self.assertRaisesRegex(ValueError, "scopes"):
            run(script()[:-2] + [("deep", Term("thorough", ("two",))), script()[-1]])
        with self.assertRaisesRegex(ValueError, "survives"):
            run(script(), Question(link="renamed"))
