"""Samples of `perf record`, and instruction costs of Callgrind, by the decoder's stages.

`samples()` reads `perf script`'s text and keeps what falls inside the driver's timed windows. A sample
in the kernel counts for the stage whose user code it interrupted or served (the first user address of
its chain), and is marked, so a stage's page faults stay with it and can still be told apart.
"""

from __future__ import annotations

import bisect
import collections
import json
import re
import subprocess
from pathlib import Path

import stages

KERNEL = 1 << 63
HEAD = re.compile(r"^\s*(?P<comm>.+?)\s+(?P<tid>-?\d+)\s+(?P<time>\d+\.\d+):\s+(?:(?P<period>\d+)\s+)?(?P<event>\S.*?):\s*$")
MMAP = re.compile(r"PERF_RECORD_MMAP2? -?\d+/-?\d+: \[(0x[0-9a-f]+)\((0x[0-9a-f]+)\) @ (0x[0-9a-f]+|0) .*?\]: (\S+) (.*)$")
LOST = re.compile(r"PERF_RECORD_LOST\w*\s+lost (\d+)")
DEPTH = 12  # frames kept of a stack: libc's own, and as far as a stage
SYSTEM = re.compile(r"(libc|libm|libgcc_s|libpthread|ld-linux|ld-)[-.\w]*\.so|\[vdso\]")
FRAME = re.compile(r"^\s+([0-9a-f]+)(?:\s|$)")


class Binary:
    """An executable's addresses: where the kernel put it, and which source each belongs to."""

    def __init__(self, exe: Path, root: Path):
        self.exe, self.root, self.maps, self.libc = Path(exe), str(root), [], []
        self.loads = []
        for line in subprocess.check_output(["readelf", "-lW", str(exe)], text=True).splitlines():
            f = line.split()
            if f and f[0] == "LOAD":
                self.loads.append((int(f[1], 16), int(f[2], 16), int(f[4], 16)))
        self.stage_of: dict[int, tuple[str, str | None, str]] = {}
        self.files_of: dict[int, tuple[str, ...]] = {}  # the attributed frame's file and those inlined in it
        text = subprocess.check_output(["nm", "-n", str(exe)], text=True).splitlines()
        self.symbols = [(int(f[0], 16), f[2]) for f in map(str.split, text) if len(f) == 3 and f[1] in "tTwW"]

    def named(self, a: int) -> tuple[str, str] | None:
        """(function, file) of an address whose lines are not the decoder's: assembly has none. The code before a block of
        assembly's first label belongs to it, and has the symbol of whatever precedes it: so where the
        symbol before is not the decoder's, the one after decides."""
        k = bisect.bisect_right(self.symbols, (a, "\x7f"))
        for _, name in self.symbols[max(k - 1, 0) : k + 1]:
            if got := stages.assembly(name, self.root):
                return got
        return None

    def mapped(self, start: int, size: int, offset: int) -> None:
        self.maps.append((start, start + size, offset))

    def address(self, ip: int) -> int | None:
        """The address in the file's own numbering, or None if the ip is not in the executable."""
        for lo, hi, offset in self.maps:
            if lo <= ip < hi:
                at = ip - lo + offset
                for off, vaddr, size in self.loads:
                    if off <= at < off + size:
                        return at - off + vaddr
        return None

    def symbolise(self, addresses) -> None:
        """Stages of addresses not looked up yet, through one `addr2line`."""
        todo = sorted(set(addresses) - set(self.stage_of))
        if not todo:
            return
        out = subprocess.run(
            ["addr2line", "-e", str(self.exe), "-a", "-i", "-f", "-C"],
            input="\n".join(hex(a) for a in todo),
            capture_output=True, text=True, check=True,
        ).stdout.splitlines()
        at, frames, k = None, [], 0
        def close():
            if at is not None:
                if all(stages.source(path, self.root) is None for _, path in frames) and (got := self.named(at)):
                    frames[:] = [got]
                self.stage_of[at] = stages.stage(frames, self.root)
                self.files_of[at] = stages.inner_files(frames, self.root)
        while k < len(out):
            if out[k].startswith("0x"):
                close()
                at, frames = int(out[k], 16), []
                k += 1
            else:
                frames.append((out[k], out[k + 1].rsplit(":", 1)[0]))
                k += 2
        close()


def windows(driver_lines) -> list[tuple[int, int, float]]:
    rows = [json.loads(x) for x in driver_lines if x.startswith("{")]
    return [(r["t0"], r["t1"], r["ms"]) for r in rows]


def samples(lines, binary: Binary, calls) -> dict:
    """Per event: the periods by call, thread, stage and kernel; and by address, for a later re-reading."""
    starts = [c[0] for c in calls]
    raw = []  # (event, call, tid, user frames from the innermost, kernel, period)
    head, user, kernel = None, [], False
    lost = 0

    def close():
        nonlocal head
        if head is not None:
            raw.append((*head[:3], tuple(user), kernel, head[3]))
        head = None

    for line in lines:
        if not line.strip():
            close()
            continue
        if "PERF_RECORD_" in line:
            m = MMAP.search(line)
            if m and "x" not in m.group(4):
                continue  # (with stacks, perf names the maps of data too, the whole file's among them)
            if m and Path(m.group(5)).name == binary.exe.name:
                binary.mapped(int(m.group(1), 16), int(m.group(2), 16), int(m.group(3), 16))
            elif m and SYSTEM.match(Path(m.group(5)).name):
                binary.libc.append((int(m.group(1), 16), int(m.group(1), 16) + int(m.group(2), 16)))
            elif "PERF_RECORD_LOST" in line:
                lost += int(m.group(1)) if (m := LOST.search(line)) else 1  # (one record stands for many samples)
            continue
        frame = FRAME.match(line)
        if frame and head is not None:
            ip = int(frame.group(1), 16)
            if ip >= KERNEL:
                kernel = kernel or not user
            elif len(user) < DEPTH and ip not in user[-1:]:  # (a call inlined there has the same address)
                user.append(ip)
            continue
        m = HEAD.match(line)
        if m:
            close()
            sec, frac = m.group("time").split(".")
            at = int(sec) * 10**9 + int(frac.ljust(9, "0"))
            k = bisect.bisect_right(starts, at) - 1
            user, kernel = [], False
            if k >= 0 and at < calls[k][1]:
                event = m.group("event").strip().rstrip(":")
                head = (event, k, int(m.group("tid")), int(m.group("period") or 1))
    close()
    where = {ip: binary.address(ip) for ip in {ip for r in raw for ip in r[3]}}
    in_libc = {ip for ip in where if where[ip] is None and any(lo <= ip < hi for lo, hi in binary.libc)}
    binary.symbolise({where[ip] for r in raw for ip in (r[3] if r[3] and r[3][0] in in_libc else r[3][:1])} - {None})
    cells: dict = collections.defaultdict(float)
    places: dict = collections.defaultdict(float)
    through: dict = collections.defaultdict(float)
    count: dict = collections.Counter()
    for event, call, tid, user, kern, period in raw:
        a = where[user[0]] if user else None
        if not user:
            st = "other_overhead"  # (the kernel's own: a thread's start or exit)
        elif a is not None:
            st = binary.stage_of[a][0]
        elif user[0] in in_libc:
            # libc's time is its caller's, as it is in brackets read inside the decoder: the nearest frame of
            # the decoder's own code, past the standard library's. One that no stage called, or whose stack was not read, stays libc's
            called = (where[ip] for ip in user[1:] if where[ip] is not None)
            a = next((c for c in called if binary.stage_of[c][1] is not None and binary.stage_of[c][0] not in stages.OUTSIDE), None)
            # (the driver frees the reference's output; it asks nothing else of libc inside a window)
            driver = a is None and any(where[ip] is not None and binary.stage_of[where[ip]][0] == "driver" for ip in user[1:])
            st = binary.stage_of[a][0] if a is not None else "driver" if driver else "libc"
            through[(event, st, kern)] += period
        else:
            st = "unmapped"  # (in no mapping that is known, so not taken for libc's: the run would hide what it lost)
        cells[(event, call, tid, st, kern)] += period
        places[(event, a if a is not None else -1, kern)] += period
        count[event] += 1
    # (without the right to see the kernel, perf says nothing and records `cpu-clock:u`)
    user_only = sorted(e for e in count if "u" in (e.rsplit("/", 1)[-1] if "/" in e else e.partition(":")[2]))
    return {"cells": cells, "places": places, "through_libc": through, "samples": dict(count), "lost": lost, "user_only": user_only}


def files_by_stage(addresses, binary: Binary) -> dict[str, list[str]]:
    """The source files that each stage's code came from: a change to one of them may change its price."""
    out: dict[str, set] = collections.defaultdict(set)
    for a in addresses:
        out[binary.stage_of[a][0]].update("src/" + f for f in binary.files_of[a])
    return {s: sorted(f) for s, f in sorted(out.items())}


INCLUDE = re.compile(r'include(?:_str|_bytes)?!\(\s*"([^"]+)"')


def with_includes(files: list[str], tree: Path) -> list[str]:
    """`files` and what they pull in by `include!` or `include_str!`: assembly is code no line table names."""
    todo, seen = list(files), set()
    while todo:
        f = todo.pop()
        if f not in seen and (tree / f).is_file():
            seen.add(f)
            if f.endswith(".rs"):
                here = Path(f).parent
                todo += [str(here / x) for x in INCLUDE.findall((tree / f).read_text()) if x.endswith((".rs", ".s")) and not test_file(x)]
    return sorted(seen)


def test_file(path: str) -> bool:
    return bool(re.search(r"(^|[/_])(tests?|checks)(\.rs$|/)", path))


def callgrind(path: Path, binary: Binary) -> tuple[list[str], dict[int, list[int]], dict[str, list[int]]]:
    """(events, self cost by address of the executable, self cost by other object) of a
    `--dump-instr=yes` profile. The line after `calls=` is what the callee cost: not self, so left out."""
    events: list[str] = []
    names: dict[str, str] = {}
    own: dict[int, list[int]] = {}
    other: dict[str, list[int]] = {}
    obj, at, skip = "", 0, False
    ref = re.compile(r"\((\d+)\)(?: (.*))?$")
    with open(path) as f:
        for line in f:
            c = line[0]
            if c in "0123456789+-*":
                parts = line.split()
                p = parts[0]
                at = at if p == "*" else at + int(p[1:]) if c == "+" else at - int(p[1:]) if c == "-" else int(p, 0)
                if skip:
                    skip = False
                    continue
                cost = own.setdefault(at, [0] * len(events)) if obj == binary.exe.name else other.setdefault(obj, [0] * len(events))
                for i, v in enumerate(parts[1:]):
                    cost[i] += int(v)
            elif line.startswith("ob="):
                m = ref.match(line[3:].rstrip("\n"))
                if m.group(2):
                    names[m.group(1)] = Path(m.group(2)).name
                obj = names[m.group(1)]
            elif line.startswith("cob=") and (m := ref.match(line[4:].rstrip("\n"))) and m.group(2):
                names[m.group(1)] = Path(m.group(2)).name
            elif line.startswith("calls="):
                skip = True
            elif line.startswith("events:"):
                events = line.split()[1:]
    binary.symbolise(own)
    return events, own, other
