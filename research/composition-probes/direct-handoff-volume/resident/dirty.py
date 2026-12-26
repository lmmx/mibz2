#!/usr/bin/env python3
"""Read archived public-call maps and fresh reference bytes without exposing addresses."""

from collections import Counter
from functools import lru_cache
import hashlib
from itertools import product
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from presence import PAGE, account, harness, local, partition

TAGS = ("work", "carry", "shrunk", "returned")
PINS = {
    "base": "72921d170349450fd761c3074f20ef09ef7f54c3",
    "t": "0105259b86ae81b8dc17b34b8cce65b6b73b6cc7",
}


def source(scratch, arm):
    """Check the staged completion barrier precedes the first observation."""
    tree = scratch / "build" / f"presence-{arm}"
    raw = (tree / "src/placed/contiguous/budget.rs").read_bytes()
    assert hashlib.sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest() == PINS[arm]
    s = raw.decode()
    closing = (
        ["let state = decode.epoch(", "at = end - state.tail.len()", "carry = state.rebind("]
        if arm == "base"
        else ["group.run(pool, decode)?", "pool?.checked(data, decode.bits)?.pause(end)"]
    )
    start = 0
    for line in [
        'sample("reserved",',
        *closing,
        "if need == 0 {",
        'sample("work",',
        "drop(carry);",
        'sample("carry",',
        "dst.truncate(at);",
        "dst.shrink_to_fit();",
        'sample("shrunk",',
        "Some((dst, shape.workers))",
    ]:
        start = s.index(line, start) + len(line)
    host = (tree / "examples/handoff.rs").read_text()
    assert host.index("let v = mibz2::decode_parallel(&d, t)") < host.index('sample("returned",')
    assert host.index('sample("returned",') < host.index('sample("verified",')


def bounds(p, r, d):
    """Tight bounds for witnessed pages within one map, ignoring other constraints."""
    assert 0 <= d <= r and 0 <= p <= r
    return max(0, p - (r - d)), min(p, d)


def core(ptr, n, unit=PAGE):
    """First full page and exclusive end, including the case of no full page."""
    a = (ptr + unit - 1) // unit
    return a, max(a, (ptr + n) // unit)


@lru_cache(maxsize=16)
def witnesses(raw, offset, unit=PAGE):
    """Use reference bytes only, with the allocation's offset within its first page."""
    assert 0 <= offset < unit
    zero = bytes(unit)
    a, b = core(offset, raw.stat().st_size, unit)
    with raw.open("rb") as src:
        src.seek(a * unit - offset)
        keys = bytearray()
        for _ in range(b - a):
            data = src.read(unit)
            assert len(data) == unit
            keys.append(data != zero)
        assert len(src.read()) < unit
    return bytes(keys)


def exercise():
    """Vary all clean, dirty and nonresident placements and every witness subset."""
    cases = 0
    observed = {}
    for n in range(1, 7):
        for memory in product([0, 1, 2], repeat=n):
            r, d = n - memory.count(0), memory.count(2)
            for bits in product([0, 1], repeat=n):
                if any(b and not m for b, m in zip(bits, memory, strict=True)):
                    continue
                match = sum(b and m == 2 for b, m in zip(bits, memory, strict=True))
                key = (sum(bits), r, d)
                lo, hi = bounds(*key)
                assert lo <= match <= hi
                observed.setdefault(key, set()).add(match)
                cases += 1
    for key, values in observed.items():
        lo, hi = bounds(*key)
        assert values == set(range(lo, hi + 1))
    edge = 0
    for unit in range(1, 9):
        for x, length in product(range(unit * 3), range(unit * 4 + 1)):
            good = [i for i in range(8) if i * unit >= x and (i + 1) * unit <= x + length]
            assert list(range(*core(x, length, unit))) == good
            edge += 1
    reads = 0
    with TemporaryDirectory() as tmp:
        for unit in range(1, 7):
            for n in range(1, unit * 6 + 1):
                raw = Path(tmp) / f"ref-{unit}-{n}"
                data = bytes(x % (2 * unit) == 0 for x in range(n))
                raw.write_bytes(data)
                for offset in range(unit):
                    want = [
                        any(data[i : i + unit])
                        for i in range(n + 1 - unit)
                        if (i + offset) % unit == 0
                    ]
                    assert witnesses(raw, offset, unit) == bytes(want)
                    reads += 1
    print("placements", cases, "sharp", len(observed), "edge", edge, "reads", reads)


def ordinary(path, intervals):
    """Restrict the inference to ordinary private anonymous VMAs in the saved maps."""
    found = set()
    active = None
    for line in path.read_text(errors="replace").splitlines():
        if head := account.HEADER.match(line):
            assert not active
            k = tuple(int(v, 16) for v in head.groups())
            active = k if k in intervals else None
            if active:
                fields = line.split()
                assert fields[1:5] == ["rw-p", "00000000", "00:00", "0"]
                assert len(fields) == 5 or fields[5] == "[heap]" or fields[5].startswith("[anon:")
                found.add(active)
                facts = {}
        elif active:
            if line.startswith("VmFlags:"):
                flags = set(line.split()[1:])
                assert {"rd", "wr"} <= flags and not flags & {"io", "pf", "ht", "mm", "sh"}
                assert facts["Anonymous"] == facts["Rss"]
                assert all(
                    facts[k] == 0
                    for k in (
                        "AnonHugePages",
                        "Swap",
                        "Private_Hugetlb",
                        "Shared_Hugetlb",
                        "FilePmdMapped",
                        "ShmemPmdMapped",
                    )
                )
                active = None
            elif line.endswith(" kB"):
                name, value, _ = line.split()
                facts[name[:-1]] = int(value)
    assert not active and found == intervals


def inspect(scratch, key, expected, raw):
    """Bound each VMA independently and compare integer page totals."""
    job = scratch / "out/presence" / "-".join(key)
    marks = account.verify(scratch, *key, expected, samples_dir=job / "samples")
    reference = witnesses(raw, marks["returned"].ptr % PAGE)
    for tag in TAGS:
        attr = marks[tag]
        flags = (job / tag).read_bytes()
        state = partition(attr, expected[0], flags)
        assert state.swapped == 0 and state.payload == state.present
        first, stop = core(attr.ptr, expected[0])
        assert stop - first == len(reference)
        assigned = lo = hi = slack = 0
        intervals = set()
        for m in attr.maps:
            begin, end = max(first, m.lo // PAGE), min(stop, m.hi // PAGE)
            if begin >= end:
                continue
            assert begin == first + assigned and m.swap == m.huge == 0
            assigned += end - begin
            intervals.add((m.lo, m.hi))
            p = reference.count(1, begin - first, end - first)
            r, d = m.rss // PAGE, m.dirty // PAGE
            a, b = bounds(p, r, d)
            slack += r - d
            lo += a
            hi += min(end - begin, b + end - begin - p, d)
        assert assigned == len(reference) and 0 <= lo <= hi <= assigned
        ordinary(job / "samples" / tag, intervals)
        print("bound", *key, tag, len(intervals), assigned, reference.count(0), slack, lo, hi)
        yield reference.count(0) == 0, slack == 0, lo == assigned


def main(scratch):
    """Verify the closed set of all 64 observations."""
    exercise()
    for arm in harness.ARMS:
        source(scratch, arm)
    print("bound file arm layout tag maps whole no_witness resident_less_dirty low high")
    verdict = Counter()
    for name in harness.FILES:
        expected = account.facts(scratch, name)
        raw = scratch / "inputs" / (name + ".raw")
        for role in product(harness.ARMS, local.LAYOUTS):
            for case in inspect(scratch, (name, *role), expected, raw):
                for hypothesis, ok in zip(("nonzero", "R=D", "full"), case, strict=True):
                    verdict[hypothesis, "met" if ok else "miss"] += 1
    assert sum(verdict.values()) == 64 * 3
    for (test, hit), count in sorted(verdict.items()):
        print("decision", test, hit, count)


if __name__ == "__main__":
    assert __debug__
    main(Path(sys.argv[1]).resolve())
