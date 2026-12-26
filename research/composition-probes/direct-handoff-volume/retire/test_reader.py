"""Synthetic negative controls for record order, mapping continuity and thread joins."""

from dataclasses import replace
from pathlib import Path
import unittest

import reader

STREAM = """\
10 openat(AT_FDCWD, "a", O_RDONLY) = 3
10 mmap(NULL, 8192, PROT_NONE, MAP_STACK, -1, 0) = 0x1000
10 clone3({flags=CLONE_THREAD, stack=0x1000, stack_size=0x1000} <unfinished ...>
11 exit(0) = ?
11 +++ exited with 0 +++
10 <... clone3 resumed> => {parent_tid=[11]}, 88) = 11
10 mmap(NULL, 24576, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS, -1, 0) = 0x4000
10 mremap(0x4000, 24576, 8192, MREMAP_MAYMOVE) = 0x4000
10 munmap(0x6000, 8192) = 0
10 openat(AT_FDCWD, "b", O_RDONLY) = 3
10 munmap(0x4000, 8192) = 0
10 exit_group(0) = ?
10 +++ exited with 0 +++
"""


def review(text):
    """Check the same markers as the real reader including an interleaved start."""
    ev, done = reader.parse(text.splitlines(keepends=True))
    who, begin, end, starts, bye = reader.lifecycle(ev, done, Path("a"), Path("b"))
    stacks = reader.stacks(ev, begin, end, starts)
    return stacks, reader.mapping(ev, who, begin, end, starts, bye, 24500, 8100)


class TestOperations(unittest.TestCase):
    """One exact trajectory plus corruptions of each assumption."""

    def test_exact(self):
        """A child can finish before its launch is printed as complete."""
        stacks, m = review(STREAM)
        self.assertEqual(stacks, (1, 1, 0, 0))
        self.assertEqual(m["scan_exits"], 1)
        self.assertEqual((m["last_unmaps"], m["unmap_bytes"]), (1, 8192))

    def test_missing(self):
        """Require unique lifetime, destination and verification markers."""
        for i, line in enumerate(STREAM.splitlines(keepends=True)):
            if "munmap(0x6000" in line:
                continue
            with self.subTest(i=i), self.assertRaises((AssertionError, KeyError, ValueError)):
                review(STREAM.replace(line, ""))

    def test_damaged(self):
        """Reject incorrect associations, changed allocations, failures and duplicates."""
        for a, b in [
            ("clone3 resumed", "clone resumed"),
            (" = 11\n", " = 22\n"),
            ("= 0x4000\n10 munmap", "= 0x9000\n10 munmap"),
            ("= 0x4000\n10 munmap", "= -1 ENOMEM\n10 munmap"),
            ("munmap(0x6000", "munmap(0x5000"),
            ("10 mremap", "10 madvise(0x5000, 4096, MADV_NORMAL) = 0\n10 mremap"),
            ("exited with 0", "exited with 1"),
            ("10 mmap(NULL, 24576", "10 mmap(NULL, 34576"),
            ("10 munmap(0x4000, 8192)", "10 munmap(0x4000, 4096)"),
            (
                '10 openat(AT_FDCWD, "b"',
                '10 openat(AT_FDCWD, "b", O_RDONLY) = 4\n10 openat(AT_FDCWD, "b"',
            ),
        ]:
            self.assertIn(a, STREAM)
            with self.subTest(a=a), self.assertRaises((AssertionError, KeyError, ValueError)):
                review(STREAM.replace(a, b))

    def test_short(self):
        """Reject a record truncated after a partial write."""
        with self.assertRaises(AssertionError):
            review(STREAM[:-1])

    def test_reuse(self):
        """Only count a reused mapping if still present when the next thread starts."""
        ev, done = reader.parse(STREAM.splitlines(keepends=True))
        _, begin, end, starts, _ = reader.lifecycle(ev, done, Path("a"), Path("b"))
        starts.append(replace(starts[0], first=8, last=8))
        self.assertEqual(reader.stacks(ev, begin, end, starts), (1, 1, 0, 1))
        ev.append(reader.Event(7, 7, 10, "munmap", "0x1000, 8192", "0"))
        with self.assertRaises(AssertionError):
            reader.stacks(ev, begin, end, starts)


if __name__ == "__main__":
    unittest.main()
