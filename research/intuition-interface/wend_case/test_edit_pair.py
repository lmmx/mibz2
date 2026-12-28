from itertools import product
import unittest
from xml.etree import ElementTree

from .edit_pair import (STATES, audit, contrast, failure, observation, set_same_name, set_shared)
from .matrix import still
from .subject import CELLS, MIRRORS, POOL


class Edits(unittest.TestCase):
    def test_enumeration(self):
        a = audit()
        self.assertEqual(tuple(a["counts"].values()), (81, 3, 0))
        self.assertEqual(len(a["failures"]), 3)
        for f in a["failures"]:
            self.assertEqual(f["law"], "PutPut")
            self.assertNotEqual(f["via"], f["direct"])

    def test_independent_edits(self):
        bits = (False, True)
        self.assertIsNone(failure(lambda q: q.shared, set_shared, bits))
        self.assertIsNone(failure(lambda q: q.right == "x", set_same_name, bits))
        for q, x, y in product(STATES, bits, bits):
            self.assertEqual(set_shared(set_same_name(q, x), y),
                             set_same_name(set_shared(q, y), x))

    def test_aliased_views(self):
        a, b = STATES[1:3]
        self.assertEqual(observation(a), observation(b))
        self.assertEqual(still(a), still(b))
        self.assertEqual(contrast()["identical_now"], [a.key, b.key])
        self.assertEqual(contrast()["after_shared"], [False, True])
        self.assertNotEqual(still(set_shared(a, True)), still(set_shared(b, True)))

    def test_readback_without_metadata(self):
        for q in POOL + MIRRORS:
            groups = list(ElementTree.fromstring(still(q)))
            self.assertEqual(len(groups), 8)
            for word, group in zip(sum(q.inventories, ()), groups[:4]):
                tokens = ["red" if node.tag.endswith("circle") else "blue" for node in group[::2]]
                self.assertEqual("-".join(tokens), word)
            for (i, j), group in zip(CELLS, groups[4:]):
                self.assertEqual(group.get("transform"), f"translate({168+j*120} {109+i*108})")
                radii = {el.get("r") for el in group}
                self.assertEqual("5" in radii, (i, j) in q.legal)
                self.assertEqual("23" in radii, (i, j) in q.equal)
