"""Negative controls for the second reading of the worker traces."""

from dataclasses import replace
import unittest

from reader import Event
from wakes import WAKE_LIMIT, census, limits, small


def calls():
    """Four notifications at one address with one successful and one racing wait."""

    def wake(i, value):
        return Event(i, i, 1, "futex", f"0x100, FUTEX_WAKE_PRIVATE, {WAKE_LIMIT}", str(value))

    def waiter(i, value, result):
        args = f"0x100, FUTEX_WAIT_BITSET_PRIVATE, {value}, NULL, FUTEX_BITSET_MATCH_ANY"
        return Event(i, i + 2, 2, "futex", args, result)

    return [
        wake(0, 0),
        waiter(1, 1, "0"),
        wake(2, 1),
        waiter(4, 2, "-1 EAGAIN (Resource temporarily unavailable)"),
        wake(5, 0),
        wake(7, 0),
    ]


class TestWakes(unittest.TestCase):
    """A single thread's generation and the whole address must both be plausible."""

    def test_count(self):
        """Check ordinary wakes, zero returns and lost races independently."""
        items = calls()
        extra = replace(items[0], args="0x200, FUTEX_WAKE_PRIVATE, 1")
        self.assertEqual(
            census([extra, *items], 3, 2),
            dict(broadcasts=4, front=1, zero=3, positive=1, successful=1, races=1, maximum=1),
        )

    def test_mutations(self):
        """Refuse missing and ambiguous addresses and impossible counter generations."""
        items = calls()
        extra = [replace(e, args=e.args.replace("0x100", "0x200")) for e in items]
        for change in [
            items[:5],
            items + extra,
            items + [replace(items[-1], args="0x100, FUTEX_WAKE_PRIVATE, 1")],
            items + [replace(items[-1], first=i, last=i) for i in (10, 11, 12)],
            items[:1] + items[2:],
            [replace(items[0], result="1"), *items[1:]],
            [
                *items[0:1],
                replace(items[1], args=items[1].args.replace(", 1,", ", 0,")),
                *items[2:],
            ],
            [*items[:3], replace(items[3], args=items[3].args.replace(", 2,", ", 4,")), *items[4:]],
            [*items[:3], replace(items[3], result="-1 EINVAL"), *items[4:]],
            [replace(items[0], last=5), *items[1:]],
        ]:
            with self.subTest(change=change), self.assertRaises(AssertionError):
                census(change, 3, 2)

    def test_bound(self):
        """One worker always publishes at the front. Two can fill the allowed window."""
        self.assertEqual(limits(1724, 10), (1768, 3448))
        self.assertEqual(small(6, 1)[1:], (12, 12, 1))
        self.assertEqual(small(10, 2)[1:], (12, 20, 9))


if __name__ == "__main__":
    unittest.main()
