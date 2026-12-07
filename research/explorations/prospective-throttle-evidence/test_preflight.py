"""Fail-closed prospective counter compatibility fixtures."""

import copy
import unittest

from preflight import problems


class CounterContract(unittest.TestCase):
    """Missing and malformed evidence never becomes measured zero."""

    def setUp(self):
        """Build a complete synthetic structured fact and zero row."""
        self.facts = {
            "facts": "ab env --facts/1",
            "throttling": True,
            "cpu_quota": {
                "state": "unlimited",
                "cpus": None,
                "hierarchy": "v2",
                "levels": ["/sys/fs/cgroup"],
                "why": None,
            },
        }
        self.row = {"throttled_n": 0, "throttled_ms": 0.0}

    def test_complete_zero(self):
        """Accept the explicitly observed zero case."""
        self.assertEqual(problems(self.facts, self.row), [])

    def test_unavailable_is_not_zero_even_with_unlimited_quota(self):
        """Keep unavailable counters distinct from quota eligibility."""
        self.facts["throttling"] = False
        self.row.update(throttled_n=None, throttled_ms=None)
        self.assertEqual(len(problems(self.facts, self.row)), 3)

    def test_no_counter_override(self):
        """Reject nonzero, nonfinite and nonnumeric counter values."""
        for value in [None, False, True, -1, 1, float("nan"), float("inf"), 10**1000, "0"]:
            for field in self.row:
                with self.subTest(value=value, field=field):
                    row = self.row | {field: value}
                    self.assertTrue(problems(self.facts, row))

    def test_missing_row_fields(self):
        """Reject missing validation observations."""
        for row in ({}, None, []):
            self.assertTrue(problems(self.facts, row))

    def test_absent_unknown_or_legacy_quota_refused(self):
        """Require effective hierarchy evidence."""
        for quota in (
            None,
            {},
            {"state": "unknown"},
            {"state": "unlimited", "cpus": None},
            {"state": "limited", "cpus": 2},
        ):
            self.assertTrue(problems(self.facts | {"cpu_quota": quota}, self.row))
        self.assertTrue(problems({}, self.row))

    def test_incomplete_structured_evidence(self):
        """Reject incomplete and contradictory quota evidence."""
        for key in self.facts["cpu_quota"]:
            facts = copy.deepcopy(self.facts)
            del facts["cpu_quota"][key]
            self.assertTrue(problems(facts, self.row), key)
        for key, value in (("levels", []), ("why", "unreadable ancestor"), ("cpus", 2)):
            facts = copy.deepcopy(self.facts)
            facts["cpu_quota"][key] = value
            self.assertTrue(problems(facts, self.row))


if __name__ == "__main__":
    unittest.main()
