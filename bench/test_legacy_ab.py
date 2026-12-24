#!/usr/bin/env python3
"""Mixed-generation `ab` comparisons: the legacy path is exact, never an exit-status pass."""

import json
from pathlib import Path
import stat
import tempfile
import unittest

import legacy_ab

PROBE_SIZE = len(
    b"".join(f"{i * 2654435761 % 1000003:07d} record\n".encode() for i in range(20000))
)
GOOD_HASH = "470cdb1dc959dba7"

# A stand-in `ab`. `validate` is the part that differs between harness generations: the
# current one answers the protocol, the old one prints usage and exits 0. `run` is the old
# driver: it records one row per ARM@EXE arm and, like the real one, exits 0 whatever the
# children did.
TEMPLATE = r"""#!/usr/bin/env python3
# __MARKER__
import json, os, sys
VALIDATE = __VALIDATE__
ROWS = __ROWS__
a = sys.argv[1:]
if a[:1] == ["validate"]:
    code, text = VALIDATE
    print(text)
    sys.exit(code)
if a[:1] == ["run"] and ROWS is not None:
    arms = a[a.index("--arms") + 1].split(",")
    with open(a[1], "w") as f:
        for arm in arms:
            row = {"round": 0, "arm": arm, "termination": "success", "out": %d, "hash": "%s"}
            who = arm.split("@")[1] if "@" in arm else sys.argv[0]
            row.update(ROWS.get(os.path.basename(who), {}))
            f.write(json.dumps(row) + "\n")
    sys.exit(0)
print("usage: ab gen DIR | ab run OUT.jsonl")
sys.exit(0)
""" % (PROBE_SIZE, GOOD_HASH)


def script(tmp: Path, name: str, validate, rows=None, marker=False) -> str:
    path = tmp / name
    text = (
        TEMPLATE.replace("__MARKER__", "ab validate/1" if marker else "")
        .replace("__VALIDATE__", repr(validate))
        .replace("__ROWS__", repr(rows))
    )
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return str(path)


CURRENT = (0, "ab validate/1 parallel")
# the 0.5.28 behaviour that stopped both recipes: usage text, exit status 0
USAGE = (0, "usage: ab gen DIR [SCALE] | ab run OUT.jsonl")


class Plan(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.tmp = Path(t.name)

    def exe(self, name, validate, rows=None, marker=False):
        return script(self.tmp, name, validate, rows, marker)

    def new(self):
        return self.exe("new", CURRENT, marker=True)

    def legacy(self, rows=None, name="old"):
        return self.exe(name, USAGE, rows if rows is not None else {})

    def test_two_current_generations_keep_the_current_driver(self):
        old = self.exe("old", CURRENT, marker=True)
        mode, driver, arms, relabel = legacy_ab.plan(self.new(), old, "mibz2-whole")
        self.assertEqual((mode, driver, relabel), ("current", self.new(), "-"))
        self.assertEqual(arms, f"mibz2-whole,mibz2-whole@{old}")

    def test_a_release_before_the_protocol_is_driven_by_its_own_harness(self):
        old = self.legacy()
        mode, driver, arms, relabel = legacy_ab.plan(self.new(), old, "mibz2-whole", self.tmp)
        self.assertEqual((mode, driver), ("legacy", old))
        # both builds are external children of the one driver, in the same order
        self.assertEqual(arms, f"mibz2-whole@{self.new()},mibz2-whole@{old}")
        self.assertEqual(relabel, f"mibz2-whole@{self.new()}")

    def test_two_releases_before_the_protocol_keep_the_newer_ones_driver(self):
        # the frozen one-core experiment compares two such commits: the newer drives as it
        # always did, after the same probe
        new = self.exe("new", USAGE, {})
        old = self.legacy()
        mode, driver, arms, relabel = legacy_ab.plan(new, old, "mibz2", self.tmp)
        self.assertEqual((mode, driver, relabel), ("current", new, "-"))
        self.assertEqual(arms, f"mibz2,mibz2@{old}")

    def test_two_releases_before_the_protocol_still_refuse_a_failed_probe(self):
        new = self.exe("new", USAGE, {"new": {"termination": "exit 2"}})
        with self.assertRaisesRegex(legacy_ab.Refused, "did not decode the probe"):
            legacy_ab.plan(new, self.legacy(), "mibz2", self.tmp)
        new = self.exe("new", USAGE, {"old": {"hash": "0000000000000000"}})
        with self.assertRaisesRegex(legacy_ab.Refused, "disagree"):
            legacy_ab.plan(new, self.legacy(), "mibz2", self.tmp)

    def test_exit_zero_is_not_validation(self):
        # `validate` exits 0 with usage text, and the old driver exits 0 whatever happened:
        # a failed child shows only in its row
        old = self.legacy({"old": {"termination": "exit 2", "broken": 1, "out": 0, "hash": ""}})
        with self.assertRaisesRegex(legacy_ab.Refused, "did not decode the probe"):
            legacy_ab.plan(self.new(), old, "nosuch-arm", self.tmp)

    def test_the_newer_builds_failed_child_is_refused_too(self):
        # the rows are keyed by executable basename; the newer one is called `new`
        old = self.legacy({"new": {"termination": "exit 2"}}, name="old2")
        with self.assertRaisesRegex(legacy_ab.Refused, "did not decode the probe"):
            legacy_ab.plan(self.new(), old, "mibz2-whole", self.tmp)

    def test_a_current_harness_that_rejects_an_arm_is_not_routed_around(self):
        # it speaks the protocol and says no: genuinely unsupported
        old = self.exe("old", (2, "unknown arm"), {}, marker=True)
        with self.assertRaisesRegex(legacy_ab.Refused, "not a legacy one"):
            legacy_ab.plan(self.new(), old, "mibz2-whole", self.tmp)

    def test_a_current_harness_with_a_wrong_reply_is_not_accepted(self):
        old = self.exe("old", (0, "ok"), {}, marker=True)
        with self.assertRaisesRegex(legacy_ab.Refused, "not a legacy one"):
            legacy_ab.plan(self.new(), old, "mibz2-whole", self.tmp)

    def test_the_newer_harness_must_accept_the_arm(self):
        new = self.exe("bad", (2, "unknown arm"), marker=True)
        with self.assertRaisesRegex(legacy_ab.Refused, "newer harness"):
            legacy_ab.plan(new, self.legacy(), "mibz2-whole", self.tmp)

    def test_an_old_executable_that_cannot_run_a_comparison_is_refused(self):
        # prints usage for everything: no rows are ever recorded
        old = self.exe("old", USAGE, rows=None)
        with self.assertRaisesRegex(legacy_ab.Refused, "recorded 0 rows"):
            legacy_ab.plan(self.new(), old, "mibz2-whole", self.tmp)

    def test_a_row_without_a_hash_or_size_is_refused(self):
        for bad in ({"hash": ""}, {"out": None}):
            with self.subTest(bad=bad):
                with self.assertRaises(legacy_ab.Refused):
                    legacy_ab.plan(self.new(), self.legacy({"old": bad}), "mibz2-whole", self.tmp)

    def test_builds_that_disagree_on_the_output_are_refused(self):
        old = self.legacy({"old": {"hash": "0000000000000000"}})
        with self.assertRaisesRegex(legacy_ab.Refused, "disagree"):
            legacy_ab.plan(self.new(), old, "mibz2-whole", self.tmp)

    def test_a_short_decode_is_refused(self):
        old = self.legacy({"old": {"out": PROBE_SIZE - 1}})
        with self.assertRaisesRegex(legacy_ab.Refused, "expected"):
            legacy_ab.plan(self.new(), old, "mibz2-whole", self.tmp)

    def test_a_missing_executable_is_refused(self):
        with self.assertRaisesRegex(legacy_ab.Refused, "not an executable"):
            legacy_ab.plan(self.new(), str(self.tmp / "absent"), "mibz2-whole", self.tmp)


class Relabel(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.runs = Path(t.name) / "runs.jsonl"

    def write(self, rows):
        self.runs.write_text(
            "".join(
                r if isinstance(r, str) else json.dumps(r, separators=(",", ":")) + "\n"
                for r in rows
            )
        )

    def test_only_the_named_arm_is_renamed_and_nothing_else_changes(self):
        keep = '{"arm":"mibz2-whole@/o/ab","wall":1e-05,"threads":4}\n'
        self.write(
            [
                '{"arm":"mibz2-whole@/n/ab","wall":1e-05,"threads":4}\n',
                keep,
                "\n",
                {"cap": "note"},
            ]
        )
        n = legacy_ab.relabel(self.runs, "mibz2-whole@/n/ab", "mibz2-whole")
        self.assertEqual(n, 1)
        lines = self.runs.read_text().splitlines(keepends=True)
        # the number's spelling and the other rows are as written
        self.assertEqual(lines[0], '{"arm":"mibz2-whole","wall":1e-05,"threads":4}\n')
        self.assertEqual(lines[1], keep)

    def test_an_absent_label_is_an_error(self):
        self.write([{"arm": "other"}])
        with self.assertRaisesRegex(legacy_ab.Refused, "no row"):
            legacy_ab.relabel(self.runs, "mibz2-whole@/n/ab", "mibz2-whole")
        self.assertEqual(json.loads(self.runs.read_text())["arm"], "other")


if __name__ == "__main__":
    unittest.main()
