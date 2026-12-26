#!/usr/bin/env python3
"""Check untimed syscall traces and emit aggregate counts with no IDs or addresses."""

import argparse
from collections import Counter
from dataclasses import dataclass
from itertools import product
from pathlib import Path
import re

import trace_public as run
from trace_public import inputs, local, stage
import read_s


@dataclass(frozen=True)
class Event:
    """Entry order and return order in strace's interleaved transcript."""

    first: int
    last: int
    tid: int
    name: str
    args: str
    result: str

    @property
    def ok(self):
        """Only zero returns and nonnegative values count as successful calls."""
        return self.result != "?" and not self.result.startswith("-")

    @property
    def value(self):
        """Parse returned integers and pointers."""
        assert self.ok
        return int(self.result, 0)

    @property
    def parts(self):
        """Positional arguments of memory and exit calls with no nested commas."""
        return self.args.split(", ")


def parse(lines):
    """Pair split calls by thread and name. Abort on truncation or unknown output."""
    pending, finished = {}, {}
    events = []
    pattern = re.compile(r"(\w+)\((.*)\)\s+= (.+)")
    resumed = re.compile(r"<\.\.\. (\w+) resumed>(.*)")
    signal = re.compile(r"--- SIG\w+ .* ---")
    for i, line in enumerate(lines):
        assert line.endswith("\n")
        tid, rest = line.strip().split(maxsplit=1)
        tid = int(tid)
        assert tid not in finished
        if rest == "+++ exited with 0 +++":
            assert tid not in pending
            finished[tid] = i
            continue
        if signal.fullmatch(rest):
            continue
        if rest.endswith("<unfinished ...>"):
            assert tid not in pending
            pending[tid] = (i, rest.removesuffix("<unfinished ...>").rstrip())
            continue
        start = i
        if match := resumed.fullmatch(rest):
            start, begin = pending.pop(tid)
            assert begin.startswith(match[1] + "(")
            rest = begin + match[2]
        assert tid not in pending
        match = pattern.fullmatch(rest)
        assert match and match[1] in run.CALLS.split(","), rest
        events.append(Event(start, i, tid, *match.groups()))
    assert not pending
    events.sort(key=lambda e: e.first)
    assert events and set(finished) == {e.tid for e in events}
    return events, finished


def only(items):
    """For required unique boundaries, absence and ambiguity are both errors."""
    seq = list(items)
    assert len(seq) == 1, len(seq)
    return seq[0]


def lifecycle(events, finished, source, raw):
    """Account for every thread in the verifier from process start through exit."""
    leader = events[0].tid

    def opened(path):
        return only(
            e
            for e in events
            if e.name == "openat" and e.tid == leader and e.ok and f'"{path}"' in e.args
        )

    begin, end = opened(source), opened(raw)
    launches = [e for e in events if e.name in ("clone3", "clone")]
    starts = [e for e in launches if e.ok]
    assert all(
        begin.last < e.first <= e.last < end.first and "CLONE_THREAD" in e.args for e in starts
    )
    assert len(starts) == len(finished) - 1
    assert {e.value for e in starts} == set(finished) - {leader}
    exits = [e for e in events if e.name == "exit"]
    assert len(exits) == len(starts)
    assert all(e.args == "0" and e.last < finished[e.tid] for e in exits)
    bye = {e.tid: e.first for e in exits}
    assert all(e.first < bye[e.value] for e in starts)
    last = only(e for e in events if e.name == "exit_group")
    assert last.tid == leader and last.args == "0" and last.first > end.last
    assert len(launches) - len(starts) == sum(not e.ok for e in launches)
    return leader, begin, end, starts, bye


def budget(scratch, name, src):
    """Replay the capacity formula after the calls using independent verified records."""
    records = scratch / "out/blocks-default" / (name + "-base")
    row = next(
        r.split()
        for r in (stage.HERE / "results-S/blocks.txt").read_text().splitlines()
        if r.startswith("blocks " + name + " ")
    )
    assert row[5] == "base" and inputs.digest(records) == row[6]
    rows = list(read_s.parse_blocks(records))
    assert len(rows) == int(row[2])
    data = src.read_bytes()

    def header(bit):
        at, rem = divmod(bit, 8)
        return not rem and at >= 4 and data[at - 4 : at - 1] == b"BZh" and 49 <= data[at - 1] <= 57

    starts = [r["bit"] for r in rows]
    total = weight = 0
    for r, end in zip(rows, starts[1:] + [len(data) * 8], strict=True):
        bit, level = r["bit"], r["level"]
        assert bit < end <= 8 * len(data) and 1 <= level <= 9
        k = 4 if header(bit) and (end == len(data) * 8 or header(end)) else 24
        charge = min(((1 << 20) * level + 8) // 9, ((end - bit + 7) // 8) * k)
        total += charge
        weight += min(charge, level * 100_000)
    assert weight >= len(data) * 8
    return min(total, 24 * len(data))


def overlaps(start, size, low, length):
    """Use half-open ranges for page operations."""
    return start < low + length and low < start + size


def stacks(events, begin, end, starts):
    """Keep the literal MAP_STACK prediction and also check clone and signal stacks."""
    launch = [
        e
        for e in events
        if e.name == "mmap" and e.ok and "MAP_STACK" in e.args and begin.last < e.first < end.first
    ]
    signals = [
        e
        for e in events
        if e.name == "sigaltstack"
        and e.ok
        and e.args.startswith("{ss_sp=0x")
        and begin.last < e.first < end.first
    ]
    assert len(signals) == len(set(s.tid for s in signals))
    stacks, alts = set(), set()

    def covering(e, addr, length):
        eligible = [
            m
            for m in launch
            if m.last < e.first and m.value <= addr and addr + length <= m.value + int(m.parts[1])
        ]
        m = max(eligible, key=lambda x: x.last)
        assert not any(
            x.ok
            and x.name == "munmap"
            and m.last < x.first < e.first
            and overlaps(int(x.parts[0], 0), int(x.parts[1]), addr, length)
            for x in events
        )
        return m

    for start in starts:
        if start.name == "clone3":
            hit = re.search(r"\bstack=(0x\w+), stack_size=(0x\w+|\d+)", start.args)
            stacks.add(covering(start, int(hit[1], 0), int(hit[2], 0)))
        else:
            hit = re.search(r"\bchild_stack=(0x\w+)", start.args)
            stacks.add(covering(start, int(hit[1], 0) - 1, 1))
    for signal in signals:
        hit = re.search(r"ss_sp=(0x\w+), ss_flags=0, ss_size=(\d+)", signal.args)
        alts.add(covering(signal, int(hit[1], 0), int(hit[2])))
    assert not stacks.intersection(alts)
    assert set(launch) == stacks.union(alts)
    assert len(alts) == len(signals)
    return len(launch), len(stacks), len(alts), len(starts) - len(stacks)


def mapping(events, who, begin, end, starts, bye, capacity, length):
    """Identify the unique successful destination mapping across its full lifetime."""
    alloc = only(
        e
        for e in events
        if e.tid == who
        and e.name == "mmap"
        and e.ok
        and begin.last < e.first < end.first
        and "MAP_ANONYMOUS" in e.args
        and "PROT_READ|PROT_WRITE" in e.args
        and capacity <= int(e.parts[1]) <= capacity + 4096
    )
    addr, old = alloc.value, int(alloc.parts[1])
    operations = [
        e
        for e in events
        if e.name in ("mremap", "munmap", "madvise")
        and alloc.last < e.first
        and int(e.parts[0], 0) == addr
    ]
    resize = only(e for e in operations if e.name == "mremap")
    drop = only(e for e in operations if e.name == "munmap" and e.ok)
    assert resize.tid == drop.tid == who
    assert alloc.last < resize.first <= resize.last < end.first <= end.last < drop.first
    assert resize.ok and resize.value == addr and int(resize.parts[1]) == old
    new = int(resize.parts[2])
    assert length <= new <= length + 4096 and int(drop.parts[1]) == new < old
    for e in events:
        if e.name not in ("munmap", "madvise", "mremap") or e == resize:
            continue
        if alloc.last < e.first < drop.first:
            extent = old if e.first < resize.first else new
            assert not overlaps(int(e.parts[0], 0), int(e.parts[1]), addr, extent), e.name
    assert all(e.last < alloc.first or alloc.last < e.first < resize.first for e in starts)
    early = [e for e in starts if e.last < alloc.first]
    exits = [bye[e.value] for e in early]
    after = [
        e
        for e in events
        if e.tid == who and e.name == "munmap" and e.ok and resize.last < e.first < end.first
    ]
    countdown = [sum(v > x for v in bye.values()) for x in (resize.last, end.first)]
    return dict(
        requested=capacity,
        mapped=old,
        shrunk=new,
        scan_starts=len(early),
        scan_exits=sum(v < alloc.first for v in exits),
        exit_after_shrink=countdown[0],
        exit_after_open=countdown[1],
        last_unmaps=len(after),
        unmap_bytes=sum(int(e.parts[1]) for e in after),
    )


def decode(scratch, name, layout, arm, width, capacity):
    """Require one completed byte-checked run and one thread-accounted transcript."""
    d = scratch / "out/retire" / f"{name}-{layout}-{arm}-{width}"
    source, raw, _ = run.files(scratch, name)
    binary = local.driver(scratch, "bare", arm, layout)
    assert inputs.digest(binary) == (d / "binary").read_text().strip()
    assert (d / "verified").read_text() == run.expectation(source, raw, width)
    assert not (d / "error").read_bytes()
    with (d / "events").open() as f:
        events, finished = parse(f)
    who, begin, end, starts, bye = lifecycle(events, finished, source, raw)
    total, regular, signal, reused = stacks(events, begin, end, starts)
    calls = Counter(e.name for e in starts)
    failed = sum(not e.ok for e in events if e.name in ("clone", "clone3"))
    counts = dict(
        starts=len(starts),
        clone=calls["clone"],
        clone3=calls["clone3"],
        failed=failed,
        stack_maps=total,
        thread=regular,
        signal=signal,
        reused=reused,
    )
    assert sum(e.name == "rseq" and e.ok for e in events if e.tid != who) == len(starts)
    assert sum(e.name == "set_robust_list" and e.ok for e in events if e.tid != who) == len(starts)
    if width >= 10:
        assert len(starts) == (18 if arm == "base" else 9)
        assert all(e.tid == who for e in starts)
        observed = mapping(events, who, begin, end, starts, bye, capacity, raw.stat().st_size)
        assert observed["scan_starts"] == 9
        assert observed["scan_exits"] == (9 if arm == "base" else 0)
        counts.update(observed)
    return counts, inputs.digest(d / "events")


def report(scratch, cases, layouts):
    """Keep shaped and direct routes separate. No timestamps or wait estimates."""
    budgets = {}
    for name, _ in cases:
        if name not in budgets:
            src, raw, hashes = run.files(scratch, name)
            assert [inputs.digest(src), inputs.digest(raw)] == hashes
            capacity = budget(scratch, name, src)
            budgets[name] = capacity
            print("budget", name, capacity, raw.stat().st_size)
    print(
        "key file layout requested arm starts clone clone3 failed stack_maps thread signal reused",
        "[requested_bytes mapped shrunk scan_starts scan_exits exit_after_shrink exit_after_open",
        "last_unmaps unmap_bytes] event_sha256",
    )
    tests, summaries = Counter(), []
    for (name, width), layout in product(cases, layouts):
        roles = {}
        for arm in run.ARMS:
            values, digest = decode(scratch, name, layout, arm, width, budgets[name])
            roles[arm] = values
            print("row", name, layout, width, arm, *values.values(), digest)
            if width >= 10:
                summaries.append(values)
                tests["direct"] += 1
                tests["at_least_ten_unmaps"] += values["last_unmaps"] >= 10
                tests["at_least_ten_MB"] += values["unmap_bytes"] >= 10_000_000
            else:
                tests["shaped"] += 1
                tests["shaped_starts"] += values["starts"] >= (2 if width == 1 else 8)
        if width >= 10:
            a, b = (roles[arm] for arm in run.ARMS)
            assert all(a[k] == b[k] for k in ["requested", "mapped", "shrunk"])
            tests["direct_pairs"] += 1
            tests["under_nine_maps"] += a["stack_maps"] - b["stack_maps"] < 9
    print("forecast", *(f"{k}={v}" for k, v in sorted(tests.items())))
    if summaries:
        for field in ["exit_after_shrink", "exit_after_open", "last_unmaps", "unmap_bytes"]:
            vals = [r[field] for r in summaries]
            print("range", field, min(vals), max(vals))


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("--layouts", choices=local.LAYOUTS, nargs="+", default=local.LAYOUTS)
    cli.add_argument(
        "--names", choices=[run.PREFIX, run.X4], nargs="+", default=[run.PREFIX, run.X4]
    )
    cli.add_argument(
        "--widths", choices=[1, 8, 10, 20], type=int, nargs="+", default=[1, 8, 10, 20]
    )
    args = cli.parse_args()
    selected = [(n, w) for n, w in run.CASES if n in args.names and w in args.widths]
    assert selected
    report(args.scratch.resolve(), selected, args.layouts)
