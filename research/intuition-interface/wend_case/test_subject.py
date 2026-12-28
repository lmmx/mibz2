import unittest
from .subject import MIRRORS, POOL, PROBES, Question, reading


class Grounding(unittest.TestCase):
    def test_entire_record(self):
        data = reading()
        self.assertEqual(set(data), {q.key for q in POOL + MIRRORS + PROBES} |
                         {"repeat/shared", "repeat/independent"})
        for q in POOL + MIRRORS + PROBES:
            case = data[q.key]
            self.assertEqual((tuple(case["left"]), tuple(case["right"])), q.inventories)
            for mode in ("default", "thorough"):
                report = case[mode]
                witnesses = set(map(tuple, report["examples"]))
                self.assertLessEqual(witnesses, q.hits)
                match report["same"]:
                    case "sometimes":
                        self.assertTrue(witnesses)
                    case "always":
                        self.assertEqual(q.hits, q.legal)
                    case "never":
                        self.assertFalse(q.hits)
                    case "unknown":
                        pass
                    case _:
                        self.fail(report)

    def test_control_and_transfer(self):
        data = reading()
        for q, expected in [(Question(), "never"), (PROBES[0], "unknown")]:
            self.assertFalse(q.hits)
            self.assertEqual(q.equal, {(1, 0)})
            self.assertEqual(data[q.key]["default"]["same"], "unknown")
            self.assertEqual(data[q.key]["thorough"]["same"], expected)
        for mode in ("shared", "independent"):
            case = data["repeat/" + mode]
            self.assertEqual(case["left"], ["red-red", "blue-blue"])
            self.assertEqual(case["right"], ["red-blue"])
            self.assertTrue(set(case["left"]).isdisjoint(case["right"]))
            self.assertEqual((case["default"]["same"], case["thorough"]["same"]),
                             ("unknown", "never"))
