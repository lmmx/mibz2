#!/usr/bin/env python3
"""Match scanner parks and caller wakeups in the existing untimed traces."""

from collections import Counter
import hashlib
from itertools import product
from pathlib import Path
import sys
import tarfile

import reader
from reader import inputs, run
import exit_cpu

PARKED = str((1 << 32) - 1)
WAKE = "FUTEX_WAKE_PRIVATE"
WAIT = "FUTEX_WAIT_BITSET_PRIVATE"
JOIN = "FUTEX_WAIT_BITSET|FUTEX_CLOCK_REALTIME"
SIGNS = {
    "sync/mpsc.rs": ["let (tx, rx) = mpmc::sync_channel(bound);"],
    "sync/mpmc/mod.rs": [
        "array::Channel::with_capacity(cap)",
        "ReceiverFlavor::Array(chan) => chan.recv(None)",
    ],
    "sync/mpmc/array.rs": [
        "self.receivers.notify();",
        "pub(crate) fn recv(&self, deadline:",
        "cx.wait_until(deadline)",
    ],
    "sync/mpmc/waker.rs": [".cx.unpark();"],
    "sync/mpmc/context.rs": ["self.inner.thread.park()", "self.inner.thread.unpark();"],
    "sys/sync/thread_parking/futex.rs": [
        "const PARKED: State = State::MAX;",
        "futex_wait(&self.state, PARKED, None);",
        "if self.state.swap(NOTIFIED, Release) == PARKED",
        "futex_wake(&self.state);",
    ],
    "sys/sync/futex/unix.rs": [
        "pub type SmallPrimitive = u32;",
        "libc::FUTEX_WAIT_BITSET | libc::FUTEX_PRIVATE_FLAG",
        "libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG",
        "libc::SYS_futex, ptr, op, 1)",
    ],
    "thread/scoped.rs": ["self.main_thread.unpark();", "scope.data.main_thread.park()"],
    "sys/thread/unix.rs": ["pthread_join("],
}


def source(scratch):
    """Follow positive-capacity sync_channel to the private Linux operation at the pin."""
    path = scratch / "rust-src-1.99.1.tar.xz"
    assert hashlib.sha256(path.read_bytes()).hexdigest() == exit_cpu.COMPONENT
    code = {}
    with tarfile.open(path, "r:xz") as tf:
        for m in tf:
            _, mark, key = m.name.partition("/library/std/src/")
            if mark and key in SIGNS:
                assert m.isfile() and key not in code
                code[key] = tf.extractfile(m).read().decode()
    for key, signs in SIGNS.items():
        cursor = 0
        for sign in signs:
            assert sign in code[key][cursor:], (key, sign)
            cursor = code[key].index(sign, cursor) + len(sign)
    team = (run.HERE.parent / "team/team.rs").read_text()
    assert team.index("report.send(") < team.index("jobs.recv()") < team.index("job.run();")
    assert team.index("reports.recv()") < team.index("setup(bits, Team")
    assert (
        "sync_channel(workers - 1)" in team and "sync_channel::<Assignment<'team, 'out>>(1)" in team
    )
    print("source", len(code), "Rust files matched", exit_cpu.COMPONENT)


def parker(e):
    """The expected value of a Rust private parking wait on this target."""
    return e.name == "futex" and e.parts[1:3] == [WAIT, PARKED]


def match(events):
    """Pair positive wake results and enrolled waits. Other addresses carry no evidence here."""
    waits = [e for e in events if parker(e)]
    known = {e.parts[0] for e in waits}
    records = [e for e in events if e.name == "futex" and e.parts[0] in known]
    wakes = [e for e in records if e.parts[1:] == [WAKE, "1"]]
    assert len(waits) + len(wakes) == len(records)
    assert all(e.ok and e.value in (0, 1) for e in wakes)
    pairs = []
    racing = []
    for e in waits:
        assert e.parts[3:] == ["NULL", "FUTEX_BITSET_MATCH_ANY"]
        if e.ok:
            assert e.value == 0
            k = reader.only(
                x
                for x in wakes
                if x.parts[0] == e.parts[0]
                and x.value == 1
                and e.first < x.last
                and x.first < e.last
            )
            assert e.tid != k.tid
            pairs.append((e, k))
        else:
            assert e.result.startswith("-1 EAGAIN")
            racing.append(e)
    assert len({k for e, k in pairs}) == len(pairs) == sum(x.value for x in wakes)
    return pairs, racing, [x for x in wakes if x.value == 0]


def classify(events, leader, scan, workers, reserve, shrink):
    """Distinguish scanner delivery, pre-reservation report, final scope and explicit join."""
    assert reserve.tid == shrink.tid == leader and reserve.last < shrink.first
    counts = Counter()
    parked = set()
    signaled = set()
    joins = [e for e in events if e.name == "futex" and "PRIVATE" not in e.parts[1]]
    for e in joins:
        assert e.parts[1] == JOIN and e.tid == leader and int(e.parts[2]) in scan
        assert e.last < reserve.first
        assert (e.ok and e.value == 0) or e.result.startswith("-1 EAGAIN")
        counts["joined" if e.ok else "join_race"] += 1
    pairs, races, zeros = match(events)
    counts["races"] = len(races)
    counts["zero"] = len(zeros)
    # A token handed over before the kernel queues the waiter can leave both
    # an EAGAIN and a zero-result wake. Check address, phase and participants
    # independently. A single address can be reused by the caller.
    for e in races:
        if e.tid != leader:
            counts["worker_race"] += 1
        elif e.last < reserve.first:
            counts["report_race"] += 1
        elif e.first > reserve.last:
            counts["completion_race"] += 1
        else:
            counts["ambiguous_race"] += 1
        corresponding = [
            z
            for z in zeros
            if z.parts[0] == e.parts[0]
            and z.tid != e.tid
            and (
                (e.last < reserve.first and z.last < reserve.first)
                or (e.first > reserve.last and z.first > reserve.last)
            )
        ]
        if len(corresponding) == 1:
            counts["same_phase_zero"] += 1
    for e, k in pairs:
        if e.tid == leader:
            if e.last < reserve.first:
                assert k.tid in scan
                counts["reports"] += 1
            else:
                assert reserve.last < e.first and e.last < shrink.first and k.tid in workers
                counts["completion"] += 1
        else:
            assert e.tid in scan and k.tid == leader
            assert reserve.last < k.first and max(e.last, k.last) < shrink.first
            assert e.tid not in parked and e.parts[0] not in signaled
            parked.add(e.tid)
            signaled.add(e.parts[0])
            counts["offers"] += 1
            if e.first < reserve.first:
                assert reserve.last < e.last
                counts["begun_before"] += 1
            elif e.first > reserve.last:
                counts["begun_after"] += 1
            else:
                counts["begun_during"] += 1
    assert (
        sum(counts[t] for t in ("begun_before", "begun_during", "begun_after")) == counts["offers"]
    )
    return counts


FIELDS = (
    "joined join_race reports offers begun_before begun_during begun_after completion races zero "
    "report_race worker_race completion_race ambiguous_race same_phase_zero"
).split()


def cases(scratch):
    """Verify the same twelve completed traces before classifying wakeups."""
    table = (run.HERE / "all.txt").read_text().splitlines()
    rows = [s.split() for s in table if s.startswith("row ") and int(s.split()[3]) >= 10]
    keys = {
        (name, layout, str(req), arm)
        for (name, req), layout, arm in product(run.CASES, run.local.LAYOUTS, run.ARMS)
        if req >= 10
    }
    assert len(rows) == len(keys) == 12 and {tuple(x[1:5]) for x in rows} == keys
    caps = {}
    for name, req in run.CASES:
        if req >= 10 and name not in caps:
            src, raw, hashes = run.files(scratch, name)
            assert [inputs.digest(src), inputs.digest(raw)] == hashes
            caps[name] = reader.budget(scratch, name, src)
    for parts in rows:
        name, layout, req, arm = parts[1:5]
        stats, digest = reader.decode(scratch, name, layout, arm, int(req), caps[name])
        assert [*map(str, stats.values()), digest] == parts[5:]
        path = scratch / "out/retire" / f"{name}-{layout}-{arm}-{req}" / "events"
        assert inputs.digest(path) == digest
        with path.open() as f:
            events, finished = reader.parse(f)
        src, raw, _ = run.files(scratch, name)
        leader, begin, end, starts, _ = reader.lifecycle(events, finished, src, raw)
        reserve = reader.only(
            e
            for e in events
            if e.name == "mmap"
            and e.tid == leader
            and e.ok
            and int(e.parts[1]) == stats["mapped"]
            and "MAP_ANONYMOUS" in e.args
        )
        shrink = reader.only(
            e
            for e in events
            if e.name == "mremap" and e.tid == leader and e.ok and e.value == reserve.value
        )
        scan = {e.value for e in starts if e.last < reserve.first}
        later = {e.value for e in starts if e.first > reserve.last}
        assert len(scan) == 9 and len(later) == (9 if arm == "base" else 0)
        calls = [e for e in events if begin.last < e.first and e.last < end.first]
        yield (
            (name, layout, req, arm),
            classify(calls, leader, scan, later or scan, reserve, shrink),
        )


def report(scratch):
    """Use additional microseconds per observed wake above the original handoff charges."""
    source(scratch)
    print("data file layout request arm", *FIELDS)
    total = Counter()
    checks = Counter()
    for k, c in cases(scratch):
        print("data", *k, *(c[t] for t in FIELDS))
        for t in FIELDS:
            total[k[-1], t] += c[t]

        def decision(label, ok):
            checks[label, "met" if ok else "miss"] += 1
            if not ok:
                print("miss", *k, label)

        if k[-1] == "base":
            decision("no_worker_park", c["offers"] == c["worker_race"] == 0)
        else:
            decision("all_woken", c["offers"] == 9)
            decision("early", c["begun_before"] >= 7)
            decision("no_native_join", c["joined"] + c["join_race"] == 0)
            cost = 140.9
            print("headroom", *k, "driver", f"{690 - 300:.1f}")
            for n in (1, 2):
                remaining = 690 - 300 - n * cost

                def price(count):
                    return f"{remaining / count:.5f}" if count else "-"

                print(
                    "additional_us",
                    *k,
                    n,
                    f"{remaining:.1f}",
                    price(c["offers"]),
                    price(c["offers"] + c["reports"]),
                )
    checks["any_report", "met" if total["t", "reports"] > 0 else "miss"] += 1
    for arm in run.ARMS:
        print("sum", arm, *(total[arm, t] for t in FIELDS))
    for key, count in sorted(checks.items()):
        print("decision", *key, count)


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]))
