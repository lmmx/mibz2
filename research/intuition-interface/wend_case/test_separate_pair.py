from itertools import combinations
import unittest
from .separate_pair import (ALL, CHANNELS, DIAGONAL, MIRRORS, NAMED, POOL, SETTINGS,
                            TABLES, report, survivors, view)


class Lessons(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = report()

    def test_minimal_by_independent_subset_search(self):
        for c, count in zip(CHANNELS, (None, 4, 4, 3)):
            result = self.data["original"]["named"][c]
            self.assertEqual(result["minimum"], count)
            if count is None:
                self.assertEqual(result["survivors"], len(NAMED))
                continue
            masks = tuple(survivors(POOL, c, tuple(NAMED.values())))
            for subset in combinations(masks, count - 1):
                common = (1 << len(NAMED)) - 1
                for bits in subset:
                    common &= bits
                self.assertGreater(common.bit_count(), 1)

    def test_all_reported_lessons_leave_only_the_target(self):
        by_key = {q.key: q for q in POOL + MIRRORS}
        target = next(iter(NAMED.values()))
        for pool in ("original", "reflected added"):
            for family, policies in [("named", tuple(NAMED.values())), ("tables", TABLES)]:
                for channel, item in self.data[pool][family].items():
                    if item["lesson"] is None:
                        continue
                    qs = [by_key[k] for k in item["lesson"]]
                    prior = (1 << len(policies)) - 1
                    for bits in survivors(qs[::-1], channel, policies):
                        prior &= bits
                    self.assertEqual(prior, 1 << policies.index(target))

    def test_hidden_orientation(self):
        results = self.data["original"]["tables"]
        self.assertEqual([results[c]["survivors"] for c in CHANNELS], [4096, 64, 64, 1])
        self.assertEqual(results["permissions"]["minimum"], 6)
        for channel in ("possible", "matches"):
            self.assertEqual(self.data["reflected added"]["tables"][channel]["minimum"], 12)
        # The table allowing only the lower triangle in free contexts fits
        # every original equality observation. A reflected comparison splits it.
        rival = tuple(m - {(0, 1)} for m in next(iter(NAMED.values())))
        self.assertIn(rival, TABLES)
        for q in POOL + MIRRORS:
            permitted = rival[SETTINGS.index((q.link, q.shared))]
            self.assertEqual(view(q, permitted, "matches") == q.hits,
                             q in POOL or q.legal == DIAGONAL)
        self.assertEqual(self.data["no inventory-only decision"],
                         ["cross/fresh/shared", "cross/fresh/independent"])
