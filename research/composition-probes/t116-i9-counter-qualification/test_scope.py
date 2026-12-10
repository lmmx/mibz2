import unittest

from f0_bounds import bounds
import perf_scope as p


def event(chain):
    frames = [
        {"ip": 100 + i, "dso": dso, "sym": {"name": name}}
        for i, (dso, name) in enumerate(chain)
    ]
    return {
        "sample": {"ip": 100},
        "symbol": chain[0][1],
        "dso": chain[0][0],
        "callchain": frames,
    }


class ScopeTests(unittest.TestCase):
    walk = ("tie_driver", "<mibz2::open::lanes::Walk>::run::<4>")
    tail = ("tie_driver", "tie_driver::main")
    copy = ("/lib/libc.so.6", "memcpy")
    start = ("tie_driver", "<mibz2::open::lanes::Walk>::start")

    def test_same_libc_leaf_in_and_out(self):
        self.assertEqual(
            p.classify(event([self.copy, self.walk, self.tail])), ("walk", False)
        )
        self.assertEqual(p.classify(event([self.copy, self.tail])), ("outside", False))

    def test_named_helper_is_not_root(self):
        self.assertEqual(p.classify(event([self.start, self.tail])), ("outside", True))
        self.assertEqual(p.classify(event([self.start, self.walk])), ("walk", True))

    def test_truncation_and_unknown(self):
        self.assertEqual(p.classify(event([self.copy])), ("unresolved", False))
        unknown = ("tie_driver", None)
        self.assertEqual(
            p.classify(event([self.copy, unknown, self.tail])), ("unresolved", False)
        )
        self.assertEqual(
            p.classify(event([self.copy, unknown, self.walk])), ("walk", False)
        )
        wrong_ip = event([self.copy, self.tail])
        wrong_ip["sample"]["ip"] = 500
        self.assertEqual(p.classify(wrong_ip), ("unresolved", False))

    def test_scope_bounds(self):
        self.assertEqual(bounds(1000, 1000, 1000, 1000, 1)["scope_only"], "inside")
        self.assertEqual(bounds(1000, 1000, 1020, 1020, 1)["scope_only"], "outside")
        self.assertEqual(bounds(1000, 1050, 1010, 1020, 1)["scope_only"], "unresolved")

    def test_module_and_unrelated_run(self):
        self.assertEqual(
            p.classify(event([("other", self.walk[1]), self.tail])), ("outside", False)
        )
        self.assertEqual(
            p.classify(event([("tie_driver", "other::run::<4>"), self.tail])),
            ("outside", False),
        )


if __name__ == "__main__":
    unittest.main()
