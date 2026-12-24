"""Validation panels and the predeclared fresh paired calls."""

import bz2
from collections import Counter
import hashlib
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "research/cost-map"))
from census_corpora import CORPORA

W = ROOT / "corpora"
SUITE = dict(CORPORA)
SUITE["onebyte"] = ROOT / "research/composition-probes/middle-workers-open/onebyte.bz2"
SUITE["x4"] = W / "wikidata-x4.bz2"
SUITE["distinct"] = W / "wikidata-distinct.bz2"
SHA = {
    "wikidata": "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
    "x4": "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e",
    "distinct": "cfa7f4a454f3a2080f240ef02a989baf57529113d2c02cba9c69e7afb1d92b00",
}


def run(bindir, *args):
    """Preserve the hardware-independent result and the direct-attempt worker count."""
    cmd = ["taskset", "-c", "0-3", str(bindir / "calls"), *(str(a) for a in args)]
    return subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True).stdout


def fixtures(work):
    """Generate valid blocks, short cycles, mixed levels and literal/word edit opportunities."""
    work.mkdir(exist_ok=True)
    mixed = bz2.compress(bytes(range(32)) * 30, 1) + bz2.compress(bytes(range(128)), 1)
    (work / "mixed.bz2").write_bytes(mixed)
    text = bytearray()
    # Ensure adjacent numbers and non-congruent prefixes. Include
    # expansions, an absent count (encoded zero) and a 255-byte split.
    freqs = [
        4,
        5,
        6,
        7,
        9,
        10,
        12,
        14,
        20,
        31,
        36,
        48,
        49,
        53,
        56,
        70,
        73,
        77,
        88,
        96,
        100,
        133,
        252,
        255,
        256,
    ]
    for i in range(10800):
        text.extend(
            (
                '{"number":%d,"property":"P%d","value":"Q%d","tail":'
                % (i, (i * 317) % 931, (i * 1009) % 943981)
            ).encode()
        )
        if i % 29 == 0:
            text.extend(bytes([48 + i % 10]) * freqs[(i // 29) % len(freqs)])
        text.extend(b'"}\n')
    (work / "counts.bz2").write_bytes(bz2.compress(bytes(text), 9))
    period = b"separated/0987/1234/probe/"
    (work / "power.bz2").write_bytes(bz2.compress(period * 27500, 9))
    (work / "fallback.bz2").write_bytes(bz2.compress(bytes(text), 1) + mixed)
    (work / "tall.bz2").write_bytes(bz2.compress(b"3" * 5015000, 9))
    for f in sorted(work.glob("*.bz2")):
        yield f.stem, f
    cases = ROOT / "research/composition-probes/fused-adaptive-open-stack/data/malformed"
    for f in sorted(cases.glob("*.bz2")):
        yield f.stem, f


def cases(bindir, mode):
    """The public VM route and an explicitly dispatched whole direct attempt."""
    for i, (name, path) in enumerate(SUITE.items()):
        if name in SHA:
            assert hashlib.sha256(path.read_bytes()).hexdigest() == SHA[name]
        if mode == "audit":
            print(f"begin {name}", file=sys.stderr, flush=True)
            print(run(bindir, "audit", path, name, 4), end="", flush=True)
        elif mode == "time":
            workers = 1 if name == "wikidata" else 4
            rounds = 12 if name == "x4" else 6
            for j, route in enumerate(["direct", "public"]):
                print(
                    run(bindir, "bench", path, name, route, workers, rounds, (i + j) % 2),
                    end="",
                    flush=True,
                )
    if mode == "audit":
        for name, path in fixtures(bindir / "fixtures"):
            print(f"mutating {name}", file=sys.stderr, flush=True)
            n = {"mixed": 512, "counts": 80, "fallback": 32, "power": 48, "tall": 12}.get(name, 64)
            print(run(bindir, "mutate", path, name, n), end="", flush=True)


def visits(path):
    """Summarise the charged diagnostics separately from the timed exports."""
    counts = Counter()
    cases = {}
    for line in path.read_text().splitlines():
        op, *vals = line.split()
        if op in ("begin", "mutating"):
            tag = op + "-" + vals[0]
            counts = Counter()
            cases[tag] = counts
        elif op == "wired":
            m, d, aa, cap, bits = map(int, vals)
            counts.update(wired=1, m=m, d=d, aa=aa, pad=4 * ((1 << bits) - m))
            counts["maxAA"] = max(counts["maxAA"], cap * 16)
        elif op == "captured":
            n, m, v, end, size, slots, widths, lng, edges, tape, hits, edits = map(int, vals)
            counts.update(captured=1, n=n, heads=v, output=end, hits=hits, edits=edits)
            for key, value in {
                "maxDict": size,
                "maxDictB": 16 * slots + widths,
                "maxLongB": lng,
                "maxEdgeB": edges * 4,
                "maxTapeB": tape,
            }.items():
                counts[key] = max(counts[key], value)
        elif op == "program":
            n, m, bits, v, ok = map(int, vals)
            counts.update(program=1, accepted=ok, declined=1 - ok)
        else:
            raise ValueError(line)
    keys = [
        "program",
        "accepted",
        "wired",
        "captured",
        "declined",
        "m",
        "d",
        "aa",
        "pad",
        "heads",
        "n",
        "output",
        "hits",
        "edits",
        "maxAA",
        "maxDict",
        "maxDictB",
        "maxLongB",
        "maxEdgeB",
        "maxTapeB",
    ]
    print("case", *keys)
    for name, c in cases.items():
        print(name, *(c[key] for key in keys))


if __name__ == "__main__":
    action, root = sys.argv[1:]
    if action == "visits":
        visits(Path(root))
    else:
        assert action in ("audit", "time")
        cases(Path(root), action)
