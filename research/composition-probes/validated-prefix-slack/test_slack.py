"""Cross-check the graph and the deadline response with actual traces or a toy graph."""

import sys
import unittest
from pathlib import Path

import slack


def verify(c):
    """Check the deadline identity and its full response curve at selected vertices."""
    times, parents, cuts = slack.graph(c)
    end = slack.N - 1, "take"
    latest = slack.deadlines(times, parents, end)
    # Independently dynamic-program suffix lengths as path lengths from each vertex.
    suffix = {v: 0 for v in times}
    for v in reversed(parents):
        if parents[v]:
            lag = times[v] - max(times[p] for p in parents[v])
            for p in parents[v]:
                suffix[p] = max(suffix[p], suffix[v] + lag)
    slack.require(all(times[end] - suffix[v] == latest[v] for v in times), "suffix lengths")
    # Trace samples are spaced through the full file, including the final take.
    zeros = [0] * slack.N
    for i in range(0, slack.N, 211):
        v = i, "ready"
        for add in (0, 1):
            zeros[i] = times[v] - latest[v] - add
            slack.require(
                slack.replay(times, parents, zeros, True)[end] == times[end] + add, "unit response"
            )
        zeros[i] = 0
    # Separate recurrence in time saved, without recalculating absolute times.
    saved = {}
    for v, ps in parents.items():
        i, k = v
        if not ps:
            saved[v] = 0
        else:
            start = max(times[p] for p in ps)
            saved[v] = min(start - times[p] + saved[p] for p in ps)
        if k == "ready":
            saved[v] += cuts[i]
    new = slack.replay(times, parents, cuts, True)
    slack.require(all(new[v] + saved[v] == times[v] for v in times), "min-plus recurrence")


class Ledger(unittest.TestCase):
    """A minimal case where every locally hidden extension accumulates."""

    def test_early(self):
        """Each of the first two publishes is early, yet delays the same worker."""
        times = {}
        parents = {}
        for i in range(3):
            times[i, "worker"] = i * 10
            parents[i, "worker"] = [] if not i else [(i - 1, "ready")]
            times[i, "ready"] = 10 + i * 10
            parents[i, "ready"] = [(i, "worker")]
            times[i, "ask"] = 24 + i
            parents[i, "ask"] = [] if not i else [(i - 1, "take")]
            times[i, "take"] = max(times[i, "ask"], times[i, "ready"])
            parents[i, "take"] = [(i, "ask"), (i, "ready")]
        extension = [-3, -3, 0]
        end = 2, "take"
        self.assertEqual(slack.replay(times, parents, extension, False)[end], 30)
        self.assertEqual(slack.replay(times, parents, extension, True)[end], 36)
        self.assertEqual(slack.deadlines(times, parents, end)[0, "ready"], 10)
        times[1, "worker"] = 9
        with self.assertRaises(ValueError):
            slack.replay(times, parents, extension, True)


if __name__ == "__main__":
    if len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        rows = list(slack.observations(Path(sys.argv.pop())))
        slack.require(len(rows) == 12, "missing rounds")
        for _, child in rows:
            verify(child)
        print("12 full time recurrences and 216 independent deadline perturbations passed")
    unittest.main()
