#!/usr/bin/env python3
"""Finite checks for the existing scanner handoff, including the disconnection paths."""

from collections import Counter
from itertools import product
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent


def reports(n, leak=None, silence=True):
    """Explore report FIFO and report sender lifetimes under all interleavings."""
    # Any launch prefix reaching caller receive can be postponed to the
    # end of launch. N=0 is the caller-only branch without any channels.
    # State = scanning, just posted, at recv, FIFO, accepted.
    todo = [(n, 0, 0, "", 0)]
    seen = set()
    end = Counter()
    while todo:
        cur = todo.pop()
        if cur in seen:
            continue
        seen.add(cur)
        scan, posted, waiting, fifo, got = cur
        assert scan + len(fifo) + got <= n
        assert scan + posted + waiting <= n
        if got == n:
            assert not scan and not fifo
            end["setup"] += 1
            continue
        if scan:
            assert len(fifo) < n
            # Good or refused report, valid receiver. Child can linger
            # before dropping its sender. Also allow a lost receiver.
            for message in ("+", "-"):
                todo.append((scan - 1, posted + 1, waiting, fifo + message, got))
            todo.append((scan - 1, posted, waiting, fifo + "+", got))
            if silence:
                todo.append((scan - 1, posted, waiting, fifo, got))
        if posted:
            todo.append((scan, posted - 1, waiting + 1, fifo, got))
        if fifo:
            if fifo[0] == "-":
                end["refused"] += 1
            else:
                todo.append((scan, posted, waiting, fifo[1:], got + 1))
        elif not (scan or posted):
            # All runnable child steps before receive have been taken.
            # A silent exit makes got < n and no report remains.
            assert silence and got < n
            senders = int(leak == "caller") + (waiting if leak == "worker" else 0)
            end["stalled" if senders else "closed"] += 1
    return len(seen), end


def delivery(n):
    """Independent check of identity, width, assignment order and cancellation."""
    totals = Counter()
    for row in product("+x-.", repeat=n):
        # x publishes successfully but has no assignment receiver.
        # - sends None. A dot exits without ever sending.
        reports = [v for v in row if v != "."]
        accepted = len(reports) == n and "-" not in reports
        for k in range(n + 1):
            totals["vectors"] += 1
            if not accepted:
                assert any(v in ".-" for v in row)
                continue
            # One free slot per child. Only the first k keep a sender.
            mailed = 0
            for i in range(k):
                if row[i] == "x":
                    assert mailed == i == row.index("x")
                    totals["cancel", k, i] += 1
                    break
                mailed += 1
            else:
                assert row[:k] == ("+",) * k
                totals["accept", k] += 1
            assert mailed <= k
    for k in range(n + 1):
        assert totals["accept", k] == 2 ** (n - k)
        for i in range(k):
            assert totals["cancel", k, i] == 2 ** (n - i - 1)
    ok = sum(totals["accept", k] for k in range(n + 1))
    cancelled = sum(totals["cancel", k, i] for k in range(n + 1) for i in range(k))
    assert ok + cancelled == (n + 1) * 2**n
    return totals["vectors"], ok, cancelled


def wakeups(n):
    """Every rendezvous timing after closure, including partial launch and no setup."""
    # For each assignment channel, the only sender either sent once
    # before dropping or dropped without sending. There is no shared
    # capacity. An existing receiver observes one job or disconnection.
    # A missing receiver is handled at send in delivery().
    checked = 0
    for launched in range(n + 1):
        for sent in range(launched + 1 if launched == n else 1):
            for parked in range(1 << launched):
                ran = 0
                for i in range(launched):
                    q = []
                    delivered = False
                    if i < sent:
                        if parked & (1 << i):
                            delivered = True
                        else:
                            q.append(i)
                    # Sender closed. A subsequent recv drains a queued
                    # value even after its sender has gone.
                    assert len(q) <= 1
                    done = delivered or bool(q)
                    assert done == (i < sent)
                    ran += done
                assert ran == sent
                checked += 1
    return checked


if __name__ == "__main__":
    assert __debug__
    assert subprocess.check_output(
        ["git", "hash-object", "team.rs", "t.patch"], cwd=HERE, text=True
    ).splitlines() == [
        "07b31757f97b6cd74426276b73dd67e950db2ba1",
        "308396eb04c7431c12bc07dfcf73829ca526e65c",
    ]
    print("W states setup refused closed stalled vectors accepted cancelled closure_masks")
    for children in range(10):
        size, end = reports(children)
        assert not end["stalled"] and end["setup"] > 0
        assert bool(end["closed"]) == bool(end["refused"]) == bool(children)
        print(
            children + 1,
            size,
            end["setup"],
            end["refused"],
            end["closed"],
            end["stalled"],
            *delivery(children),
            wakeups(children),
        )
    for holder, want in (("caller", 2), ("worker", 3)):
        found = []
        for w in range(1, want + 1):
            _, fault = reports(w - 1, holder)
            if fault["stalled"]:
                found.append(w)
            _, refusal = reports(w - 1, holder, silence=False)
            assert not refusal["stalled"]
        assert found == [want]
        print("first_stall", holder, found[0], "none_if_refused")
