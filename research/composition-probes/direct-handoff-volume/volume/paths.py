#!/usr/bin/env python3
"""Identify plan-to-finish transfers forced by job order alone."""

from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys

import gates

SAME, DIFFERENT, IDLE = 1, 2, 4
HERE = Path(__file__).resolve().parent


class Flow:
    """Jobs carry one worker. Between events, the rest travel on idle edges."""

    def __init__(self, jobs, d, all_first):
        self.jobs, self.d = jobs, d
        self.events = gates.ordered(jobs)
        self.start = {}
        self.idle = []
        self.release = [len(self.events)] * d
        for e, (kind, k, w) in enumerate(self.events):
            assert e >= 0
            if kind in (0, 2):
                self.release[w] = min(self.release[w], e)
                self.start[e] = jobs[k].published if kind == 0 else jobs[k].returned
        if all_first:
            self.release = [0] * d
        live = 0
        for e, (kind, _, _) in enumerate(self.events):
            live += 1 if kind in (0, 2) else -1
            room = sum(r <= e for r in self.release) - live
            assert 0 <= room <= d
            self.idle.append(room)
        assert live == 0 and len(self.start) == 2 * len(jobs)
        enter = set(self.start.values())
        assert len(enter) == len(self.start)
        for e, room in enumerate(self.idle):
            flow_in = self.release.count(e) + (self.idle[e - 1] if e else 0) + int(e in enter)
            assert flow_in == room + int(e in self.start)

    def relation(self, i, choose=None):
        """Track possible worker continuations. Optional output gives a witness path."""
        j = self.jobs[i]
        a, b = j.published, j.pickup
        prev = {a: None}
        across = None
        for e in range(a, b):
            if e not in prev:
                continue
            if self.idle[e]:
                prev.setdefault(e + 1, e)
            if e in self.start:
                dest = self.start[e]
                assert dest != b
                if dest > b:
                    across = e
                else:
                    prev[dest] = e
        result = 0
        if b in prev:
            result |= SAME
            if min(self.idle[a:b]) > 0:
                result |= IDLE
        bypass = across is not None or (b in prev and self.idle[b] > 0)
        if bypass:
            result |= DIFFERENT
        assert result & (SAME if j.planner == j.finisher else DIFFERENT)
        if choose is None:
            return result
        assert choose in (SAME, DIFFERENT) and choose & result
        if choose == SAME:
            path = {b}
            k = b
        elif across is not None:
            path = {across}
            k = across
        else:
            path = set()
            k = b
        while k != a:
            p = prev[k]
            if k != p + 1 or (self.start.get(p) == k and not self.idle[p]):
                assert self.start[p] == k
                path.add(p)
            else:
                assert self.idle[p]
            k = p
        return path

    def witness(self, i, choose):
        """Follow one requested path after the original plan. Fill all other starts."""
        j = self.jobs[i]
        path = self.relation(i, choose)
        owners = {}
        live = set()
        for e, (kind, k, w) in enumerate(self.events):
            if kind in (0, 2):
                free = {u for u in range(self.d) if self.release[u] <= e and u not in live}
                if e < j.published:
                    use = w
                elif e in path:
                    use = j.planner
                elif e <= j.pickup:
                    use = min(free - {j.planner})
                else:
                    use = min(free)
                assert use in free
                owners[k, kind] = use
                live.add(use)
            else:
                live.remove(owners[k, kind - 1])
        assert not live
        trial = [
            replace(v, planner=owners[k, 0], finisher=owners[k, 2]) for k, v in enumerate(self.jobs)
        ]
        assert (trial[i].planner == trial[i].finisher) == (choose == SAME)
        gates.walk(trial, self.d, self.d * 4, [1] * len(trial))


def observed(jobs):
    """Check for foreign assignments between a local plan and finish on the original worker."""
    last = {}
    answer = {}
    for kind, i, w in gates.ordered(jobs):
        if kind not in (0, 2):
            continue
        if kind == 2:
            answer[i] = last.get(w) == (0, i)
        last[w] = (kind, i)
    return answer


def classify(jobs, mass, d, all_first):
    """Give each block its own most favorable path, without adding choices to a joint gain."""
    f = Flow(jobs, d, all_first)
    immediate = observed(jobs)
    c = Counter()
    flags = []
    tests = {SAME: [], DIFFERENT: []}
    for i, (x, j) in enumerate(zip(mass, jobs, strict=True)):
        v = f.relation(i)
        flags.append(v)
        if j.finisher == j.planner:
            c["local"] += x
            if v & DIFFERENT:
                tests[DIFFERENT].append((x, i))
                c["local_optional"] += x
            else:
                c["compulsory"] += x
            if v & IDLE:
                c["local_idle"] += x
            if immediate[i]:
                assert v & IDLE
                c["local_clean"] += x
        else:
            c["remote"] += x
            if v & SAME:
                c["movable"] += x
                tests[SAME].append((x, i))
            else:
                c["forced"] += x
            if v & IDLE:
                c["remote_idle"] += x
        if v & IDLE:
            c["empty"] += x
        if v & SAME:
            c["possible"] += x
    for choice, pairs in tests.items():
        if pairs:
            x, i = max(pairs)
            f.witness(i, choice)
            c["witness"] += 1
    assert c["local_clean"] <= c["local_idle"] <= c["local"]
    assert c["remote_idle"] <= c["movable"] <= c["remote"]
    assert c["forced"] + c["movable"] == c["remote"]
    assert c["compulsory"] + c["local_optional"] == c["local"]
    assert c["possible"] + c["forced"] == sum(mass)
    assert c["empty"] == c["local_idle"] + c["remote_idle"]
    return c, flags


KEYS = "local remote compulsory local_optional forced movable local_clean local_idle remote_idle witness".split()


def report(root):
    """Test the registered predictions against all authenticated orders."""
    records = (HERE / "certificate.txt").read_text().splitlines()
    print("stock layout arm file request release", *KEYS)
    print(
        "ratios layout arm file request forced_share movable_vs_joint idle_on_movable initial_effect"
    )
    counts = Counter()

    def mark(tag, ok):
        counts[tag, "met" if ok else "miss"] += 1
        if not ok:
            print("miss", label, tag)

    total = 0
    witness = 0
    for label, d, rows, jobs in gates.cases(root):
        total += len(jobs)
        mass = list(map(gates.check.payload, rows))
        a, flags = classify(jobs, mass, d, False)
        b, full = classify(jobs, mass, d, True)
        assert all(x & y == x for x, y in zip(flags, full, strict=True))
        witness += a["witness"] + b["witness"]
        for k, c in (("seen", a), ("all", b)):
            print("stock", label, k, *(c[t] for t in KEYS))
        (rec,) = [x.split() for x in records if x.startswith("input " + label + " ")]
        local, transferred, gain = map(int, rec[-3:])
        assert a["local"] == local and a["remote"] == transferred
        assert 0 <= gain <= a["movable"]
        if d == 1:
            assert a["compulsory"] == a["empty"] == sum(mass)
            continue

        def ratio(x, y):
            return "-" if not y else f"{x / y:.7f}"

        print(
            "ratios",
            label,
            ratio(a["forced"], transferred),
            ratio(a["movable"], gain),
            ratio(a["remote_idle"], a["movable"]),
            ratio(a["empty"], b["empty"]),
        )
        name, width = label.split()[-2:]
        if name == "wikidata-x4" and width == "10":
            mark("forced", 4 * a["forced"] > transferred)
            mark("compulsory", a["compulsory"] > 0)
            mark("movable", 2 * a["movable"] >= 3 * gain)
            mark("empty", 2 * a["remote_idle"] < a["movable"])
            mark("release", 10 * a["empty"] >= 9 * b["empty"])
        if name == "wikidata-distinct":
            mark("long", 2 * a["forced"] > transferred)
    assert total == 52704
    print("verified", total, witness)
    for (tag, result), n in sorted(counts.items()):
        print("condition", tag, result, n)


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]))
