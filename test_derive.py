import unittest
from derive import Term, account, run


class Derivation(unittest.TestCase):
    def test_exchange_producers(self):
        a, b = [run(account(route=r))["steps"] for r in ("forward", "inverse")]
        self.assertEqual(a[5:], b[5:])
        self.assertNotEqual(a[2]["prose"], b[2]["prose"])
        self.assertEqual(a[5]["witness"]["difference"], 9)
        self.assertEqual(a[6]["answer"]["word"], list(b"a banana, "))

    def test_rejections(self):
        a = account()
        for s in [
            a[1:], a[:3] + [a[-2]], a + [("x", Term("remove", ("one", "other")))],
            a + [("x", Term("compare", ("problem", "next")))],
            a + [("x", Term("compare", ("problem", "change")))],
            a + [("x", Term("faster", ("saving",)))],
            a + [("x", Term("intended", ("saving",)))],
            a + [("x", Term("forward", ("stops",), 5))],
            a + [("x", Term("distinguish", ("problem", "one", "next")))],
        ]:
            with self.subTest(s=s[-1]), self.assertRaises(ValueError):
                run(s)

    def test_positive(self):
        log = run(account()[:2] + [("loop", Term("forward", ("stops",), 11))], "loop")
        self.assertEqual(log["steps"][-1]["answer"],
                         dict(start=11, word=list(b"banana"), end=11))


if __name__ == "__main__":
    unittest.main()
