#!/usr/bin/env python3
"""bench-scanner-window-composition-i9: `i9.py run OUT INPUTS BASE_EXE WINDOW_EXE`, `i9.py score OUT`,
`i9.py inputs DIR CUT CHUNKS...`. README.md beside this file holds the cells, the reading and the
predictions, frozen before any data."""

import bz2
import glob
import hashlib
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

ROUNDS = 12
SETTLE = float(os.environ.get("SETTLE", "1.5"))
T95 = 2.201  # (11 degrees of freedom)
THREADS = (10, 8, 20)
PRIMARY = ("wikidata-x4", "distinct-1200")
INPUTS = (*PRIMARY, "wikidata-x1", "text-x8")
TO_POOL = {*PRIMARY, "wikidata-x1"}
# (program, reader): `serial` is BzReader::parallel, `route` the pool or `serial` by the header
ARMS = {
    "scanner": ("base", "serial"),
    "scanner+window": ("window", "serial"),
    "pool": ("base", "route"),
    "pool+window": ("window", "route"),
}
# name: (numerator, denominator)
RATIOS = {
    "window on the scanner": ("scanner+window", "scanner"),
    "window with the pool": ("pool+window", "pool"),
    "pool": ("pool", "scanner"),
    "both": ("pool+window", "scanner"),
}
SHA256 = {
    "wikidata-x4": "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e",
    "distinct-1200": "7a5e6d1c2143485d3de8810d039f4a227cbb5828b423bb8731f38f4fe0427ba2",
}


def decode(exes, arm, path, threads, check=False):
    """One decode in its own process."""
    program, reader = ARMS[arm]
    if reader == "route" and threads == 20:
        reader = "route-w10"  # (#3923's admitted form: ten decoding threads)
    argv = [exes[program], reader, path, str(threads)] + ["check"] * check
    p = subprocess.run(argv, capture_output=True, text=True)
    if p.returncode:
        raise SystemExit(f"{arm} {path}: exit {p.returncode}: {p.stderr[-800:]}")
    f = p.stdout.rstrip("\n").split("\t")
    keys = {"wall": float(f[2]), "cpu": float(f[3]), "rss": int(f[4]), "bytes": int(f[5])}
    return {**keys, "crc": f[6], "note": f[7] if len(f) > 7 else ""}


def sent_right(name, arm, note):
    """A pool arm's decode went to the reader README.md says, and the pool repaired no block."""
    if not arm.startswith("pool"):
        return True
    pool = name in TO_POOL
    return f"suits the pool: {str(pool).lower()}" in note and (not pool or "repaired: 0," in note)


def run(out, inputs, exes):
    """Compare every arm's output on every input, then time the grid."""
    size = {}
    for name in INPUTS:
        got = {a: decode(exes, a, str(inputs / f"{name}.bz2"), 10, check=True) for a in ARMS}
        if len({(r["bytes"], r["crc"]) for r in got.values()}) != 1:
            raise SystemExit(f"{name}: outputs differ: {got}")
        size[name] = got["scanner"]["bytes"]
    with (out / "rows.jsonl").open("w") as o:
        for t in THREADS:
            for name in INPUTS:
                for i in range(-1, ROUNDS):  # (round -1 is a warm-up, dropped)
                    k = i % len(ARMS)
                    order = [*ARMS][k:] + [*ARMS][:k]
                    for arm in order if i // len(ARMS) % 2 == 0 else order[::-1]:
                        time.sleep(SETTLE)
                        r = decode(exes, arm, str(inputs / f"{name}.bz2"), t)
                        if r["bytes"] != size[name]:
                            raise SystemExit(f"{name} {arm}: {r['bytes']} bytes")
                        if i >= 0:
                            row = {"threads": t, "input": name, "round": i, "arm": arm, **r}
                            print(json.dumps(row), file=o, flush=True)


def interval(logs):
    """The geometric mean and its 95% Student t interval."""
    mean = sum(logs) / len(logs)
    half = T95 * math.sqrt(sum((v - mean) ** 2 for v in logs) / (len(logs) - 1) / len(logs))
    return [math.exp(v) for v in (mean, mean - half, mean + half)]


def placement(cells):
    """The reading at one thread count, from the primaries' `window with the pool` intervals."""
    if any(low > 1 and ratio > 1.01 for ratio, low, _ in cells):
        return "LOSS"
    gains = any(high < 1 for _, _, high in cells)
    return "GAIN" if gains and not any(low > 1 for _, low, _ in cells) else "LEVEL"


def score(out):
    """Print every ratio, the interactions and the reading at each thread count."""
    rows = {}
    for line in (out / "rows.jsonl").open():
        r = json.loads(line)
        cell = rows.setdefault((r["threads"], r["input"], r["arm"]), {})
        if r["round"] in cell:
            raise SystemExit(f"INVALID: a repeated run: {line}")
        if not all(math.isfinite(r[k]) and r[k] > 0 for k in ("wall", "rss")):
            raise SystemExit(f"INVALID: a time or peak: {line}")
        if not sent_right(r["input"], r["arm"], r["note"]):
            raise SystemExit(f"INVALID: not decoded as registered: {line}")
        cell[r["round"]] = r
    if set(rows) != {(t, n, a) for t in THREADS for n in INPUTS for a in ARMS}:
        raise SystemExit("INVALID: not the registered cells")
    if any(set(c) != set(range(ROUNDS)) for c in rows.values()):
        raise SystemExit("INVALID: an incomplete cell")
    text, readings = [], []
    for t in THREADS:
        judged = []
        for name in INPUTS:
            logs = {}
            for what, (a, b) in RATIOS.items():
                line = f"{t:2} {name:13} {what:21}"
                for m in ("wall", "rss"):
                    pairs = [
                        (rows[t, name, a][i][m], rows[t, name, b][i][m]) for i in range(ROUNDS)
                    ]
                    v = [math.log(x / y) for x, y in pairs]
                    r = interval(v)
                    line += f"  {m} {r[0]:.3f} [{r[1]:.3f}, {r[2]:.3f}]"
                    if m == "wall":
                        logs[what] = v
                        if what == "window with the pool" and name in PRIMARY:
                            judged.append(r)
                text.append(line)
            pair = zip(logs["window with the pool"], logs["window on the scanner"])
            r = interval([p - s for p, s in pair])
            text.append(
                f"{t:2} {name:13} interaction            wall {r[0]:.3f} [{r[1]:.3f}, {r[2]:.3f}]"
            )
            for arm in ARMS:
                walls = sorted(rows[t, name, arm][i]["wall"] for i in range(ROUNDS))
                median = (walls[ROUNDS // 2 - 1] + walls[ROUNDS // 2]) / 2
                slow = sum(w > 1.3 * median for w in walls)
                text.append(
                    f"{t:2} {name:13} {arm:15} median {median * 1e3:.1f} ms, {slow} over 1.3 times it"
                )
        readings.append(f"{t}:{placement(judged)}")
    text.append("VERDICT window with the pool " + ",".join(readings))
    (out / "summary.txt").write_text("\n".join(text) + "\n")
    (out / "outcome.txt").write_text(text[-1] + "\n")
    print("\n".join(text))


def make_inputs(d, cut, chunks):
    """Write the four inputs and print their digests; the first two must be #3923's."""

    def put(name, data):
        (d / f"{name}.bz2").write_bytes(data)

    x1 = Path("corpora/wikidata.bz2").read_bytes()
    put("wikidata-x1", x1)
    put("wikidata-x4", x1 * 4)
    head = d / "prefix.bin"
    head.write_bytes(b"".join(Path(c).read_bytes() for c in chunks))
    subprocess.run([cut, head, d / "distinct-1200.bz2", "1200"], check=True, stdout=2)
    head.unlink()
    # (tracked files, so the pin fixes these bytes)
    prose = b"".join(Path(f).read_bytes() for f in sorted(glob.glob("docs/journal/*.md")))
    put("text-x8", bz2.compress(prose[:8_000_000]) * 8)
    for name in INPUTS:
        digest = hashlib.sha256((d / f"{name}.bz2").read_bytes()).hexdigest()
        print(digest, name)
        if SHA256.get(name, digest) != digest:
            raise SystemExit(f"{name}: not the pinned input")


if __name__ == "__main__":
    if sys.argv[1] == "run":
        run(Path(sys.argv[2]), Path(sys.argv[3]), {"base": sys.argv[4], "window": sys.argv[5]})
    elif sys.argv[1] == "score":
        score(Path(sys.argv[2]))
    else:
        make_inputs(Path(sys.argv[2]), sys.argv[3], sys.argv[4:])
