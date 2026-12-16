"""Pre-time parity, delivery and allocation witnesses. Run from the repo root."""

import argparse
import collections
import contextlib
import re
import struct
import subprocess
import tempfile
from pathlib import Path

from build import TARGET
from data import ARMS, GUARDS, LOGS, OUT, digest, inputs, metadata


def exe(arm):
    return TARGET / arm / "decode"


def cases(arms=ARMS, packet=OUT):
    pack = (packet / "cases.bin").read_bytes()
    source = LOGS if packet == OUT else packet
    label, valid, malformed, checksum = (source / "inputs.txt").read_text().splitlines()[-1].split()
    assert label == "cases" and digest(pack) == checksum
    print("packet", checksum, flush=True)
    reference = subprocess.check_output([exe("vm"), "1", "cases", packet / "cases.bin"])
    assert reference.startswith((packet / "valid.bin").read_bytes())
    for width in (1, 4, 10):
        for arm in arms:
            args = [exe(arm), str(width), "cases", packet / "cases.bin"]
            data = reference if (width, arm) == (1, "vm") else subprocess.check_output(args)
            if data != reference:
                i = next((i for i, (x, y) in enumerate(zip(data, reference)) if x != y),
                         min(len(data), len(reference)))
                raise AssertionError((arm, width, i, data[i:i+128], reference[i:i+128]))
            at = ok = err = 0
            while at < len(data):
                length, = struct.unpack_from("<Q", data, at)
                if length >= 1 << 63:
                    length ^= (1 << 64) - 1
                    err += 1
                else:
                    ok += 1
                at += 8 + length
            assert at == len(data) and ok + err == int(valid) + int(malformed)
            print("cases", arm, width, ok, err, digest(data), flush=True)


def full(names=None, arms=ARMS):
    for name, answer in metadata(names).items():
        packed, raw = inputs(name)
        for arm in arms:
            data = subprocess.check_output([exe(arm), "10", packed, raw])
            expected = tuple(map(int, data.split()[:2]))
            assert expected == answer, (arm, name, expected, answer)
            print("verified", name, arm, *expected, flush=True)


def witness(names=None, arms=ARMS):
    for name, answer in metadata(names).items():
        packed, _ = inputs(name)
        for width in ((10, 4) if name == "x4" else (10,)):
            for arm in arms:
                proc = subprocess.run([exe(arm + "-witness"), str(width), packed],
                                      text=True, capture_output=True, check=True)
                assert tuple(map(int, proc.stdout.split()[:2])) == answer
                rows = collections.defaultdict(list)
                for line in proc.stderr.splitlines():
                    tag, *v = line.split()
                    rows[tag].append(tuple(map(int, v)))
                placed = rows["placed"]
                assert len(placed) <= 1
                workers = placed[0][1] if placed else 0
                tickets = rows["ticket"]
                spells = rows["spell"]
                print("route", name, width, arm, workers,
                      "plans", len(tickets), "finished", len(spells), flush=True)
                if name in ("x4", "x1") and arm != "vm":
                    assert workers == width
                    if arm in ("early", "late"):
                        count = 233 * (4 if name == "x4" else 1)
                        assert len(tickets) == len(spells) == count
                        assert sorted(x[1] for x in tickets) == sorted(x[0] for x in spells)
                if tickets:
                    n, length, m, held, scratch, pages = zip(*tickets)
                    print("storage", name, width, arm, sum(n), sum(length), sum(m),
                          sum(held), max(held), max(scratch), sum(pages),
                          sum(x[1] for x in spells), max((x[2] for x in spells), default=0),
                          flush=True)


def allocations(arms=ARMS):
    # Separate unscored process, resident input read plus decoder plus exit.
    # One file per thread avoids interleaved unfinished system calls.
    name = "x4"
    packed, _ = inputs(name)
    want = metadata([name])[name]
    events = "brk,mmap,mremap,mprotect,munmap,madvise"
    for arm in arms:
        with tempfile.TemporaryDirectory(dir=TARGET) as folder:
            dst = Path(folder) / "alloc"
            output = subprocess.check_output(["strace", "-ffqq", "-e", "trace=" + events,
                                              "-o", dst, exe(arm), "10", packed])
            assert tuple(map(int, output.split()[:2])) == want
            counts = collections.Counter()
            for path in Path(folder).glob("alloc.*"):
                for line in path.read_text().splitlines():
                    if not line or line.startswith("---"):
                        continue
                    match = re.fullmatch(r"(\w+)\((.*)\)\s*=\s*(.*)", line)
                    assert match, line
                    event, values, result = match.groups()
                    fields = values.split(", ")
                    if result.startswith("-1"):
                        counts[event + "_failure", 0, 0] += 1
                        continue
                    size = 0 if event == "brk" else int(fields[1])
                    if event == "mmap":
                        if "MAP_ANONYMOUS" not in values:
                            event += "_file"
                        elif "MAP_STACK" in values:
                            event += "_stack"
                        elif "PROT_NONE" in values:
                            event += "_reserved"
                        else:
                            event += "_anon"
                    elif event == "mprotect":
                        event += "_rw" if "PROT_WRITE" in values else "_other"
                    elif event == "madvise":
                        event += "_" + fields[2]
                    counts[event, size, int(fields[2]) if event == "mremap" else 0] += 1
            for (event, size, to), count in sorted(counts.items()):
                print(arm, event, size, to, count, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    jobs = {"cases": cases, "full": full, "witness": witness, "alloc": allocations}
    parser.add_argument("check", choices=jobs)
    parser.add_argument("--arms", nargs="+", choices=ARMS)
    parser.add_argument("--packet", type=Path, default=OUT)
    parser.add_argument("--names", nargs="+", choices=["x4", "x1", *GUARDS])
    opts = parser.parse_args()
    job = opts.check
    assert job == "cases" or opts.packet == OUT
    assert job in ("full", "witness") or not opts.names
    suffix = "".join("-" + a for a in (opts.arms or []) + (opts.names or []))
    with (LOGS / (job + suffix + ".txt")).open("w") as log:
        with contextlib.redirect_stdout(log):
            if job == "cases":
                cases(opts.arms or ARMS, opts.packet)
            elif job in ("full", "witness"):
                jobs[job](opts.names, opts.arms or ARMS)
            else:
                allocations(opts.arms or ARMS)
    print(job, "ok")
