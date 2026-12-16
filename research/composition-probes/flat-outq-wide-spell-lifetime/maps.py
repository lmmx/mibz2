"""Reduce separate untimed strace -ff captures to address-free mapping records."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import sys

from direct import OUTPUT, X4


def parse(line):
    m = re.fullmatch(r"(mmap|mremap|munmap|brk)\((.*)\)\s+= (.*)", line)
    if not m:
        raise ValueError(line)
    name, raw, result = m.groups()
    args = raw.split(", ")
    assert not result.startswith("-1"), line
    if name == "brk":
        return (name, 0, 0, "query" if args[0] == "NULL" else "set", "-")
    size = int(args[1])
    if name == "mmap":
        return (name, 0, size, args[2], args[3])
    if name == "mremap":
        return (name, size, int(args[2]), "same" if args[0] == result else "moved", args[3])
    return (name, size, 0, "-", "-")


def capture(directory):
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(("arm", "thread", "index", "call", "old", "new", "detail", "flags"))
    for arm in ("stock", "project"):
        assert (directory / f"{arm}-output").read_text().split()[0] == OUTPUT[X4]
        assert (directory / f"{arm}-width").read_text().split() == ["width", "10"]
        files = sorted(directory.glob(f"{arm}.[0-9]*"))
        assert files
        for t, file in enumerate(files):
            for i, line in enumerate(file.read_text().splitlines()):
                if line.startswith("--- "):
                    continue
                writer.writerow((arm, t, i, *parse(line)))


def report(table):
    with table.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    for arm in ("stock", "project"):
        data = [r for r in rows if r["arm"] == arm]
        calls = Counter(r["call"] for r in data)
        maps = [r for r in data if r["call"] == "mmap" and "MAP_ANONYMOUS" in r["flags"]
                and "PROT_WRITE" in r["detail"]]
        remaps = [r for r in data if r["call"] == "mremap"]
        largest = max(int(r["new"]) for r in maps)
        delta = sum(int(r["new"]) - int(r["old"]) for r in remaps)
        print(arm, "calls", sorted(calls.items()))
        print(arm, "writable anonymous mappings", len(maps),
              "requested", sum(int(r["new"]) for r in maps), "largest", largest)
        print(arm, "mremap net change", delta, "changed base",
              sum(r["detail"] == "moved" for r in remaps))
        print(arm, "large resize", [(r["old"], r["new"], r["detail"]) for r in remaps
                                   if int(r["old"]) > 100_000_000])
        print(arm, "901120 to 1802240", sum(int(r["old"]) == 901120 and
                                           int(r["new"]) == 1802240 for r in remaps))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("capture", "report"))
    parser.add_argument("source", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Enable assertions")
    (capture if args.mode == "capture" else report)(args.source)
