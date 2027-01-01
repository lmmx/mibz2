"""Run only the observed release. Check every byte. None of these timers is a benchmark."""

import bz2
import csv
import hashlib
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from export import OLD, PRIOR, ROOT, P, sha

D = P / "data"
WIKI = ("wikidata-x4", "wikidata", "wikidata-h06")


def read(path):
    """Read a headered tab-separated receipt."""
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def ledger(path, fields):
    """Create a new tab-separated receipt and write its header."""
    f = path.open("x", buffering=1)
    w = csv.writer(f, delimiter="\t", lineterminator="\n")
    w.writerow(fields.split())
    return f, w


def pinned(work):
    """Materialize the original C4 evidence once within the run directory."""
    # Materialize the earlier frozen analysis and its error generators at the original revision.
    dest = work / "pin"
    if not dest.exists():
        dest.mkdir(parents=True)
        raw = subprocess.check_output(["git", "archive", PRIOR, OLD], cwd=ROOT)
        subprocess.run(["tar", "xf", "-", "-C", dest], input=raw, check=True)
    return dest / OLD


def exe(w, l):
    """Locate the observed release binary for one layout."""
    return w / l / "release/examples/c4probe"


def launch(w, l, z, expected, mode, columns):
    """Run one fresh direct call with the specified output limits and observer."""
    cmd = [exe(w, l), z, "4", mode]
    if expected is not None:
        cmd.append(expected)
    env = {**os.environ, "C4_COLUMNS": str(columns)}
    proc = subprocess.run(cmd, capture_output=True, text=True, env=env, timeout=240)
    assert not proc.returncode and not proc.stderr, (cmd, proc.stderr[-1300:])
    return proc.stdout.strip()


def valid(w, fixtures):
    """Check source hashes, reference bytes, mode coverage and all column headers."""
    source = pinned(w) / "data"
    digest = {}
    for r in read(source / "checks.tsv"):
        assert digest.setdefault(r["file"], r["hash"]) == r["hash"]
    inputs = [x.split("\t") for x in (source / "inputs.tsv").read_text().splitlines()]
    assert len(inputs) == len(digest) == 9
    for name, z, size, raw in inputs:
        f = fixtures / name
        assert (f.stat().st_size, sha(f), sha(f.with_suffix(".bz2"))) == (int(size), raw, z)
    print("All nine reference and compressed hashes verified", flush=True)
    (D / "inputs.tsv").write_bytes((source / "inputs.tsv").read_bytes())
    prior = {
        (r["case"], r["layout"], int(r["place"])): r
        for r in read(source / "census.tsv")
        if r["edited"] == "0"
    }
    fd, rows = ledger(
        D / "calls.tsv",
        "case layout mode exe_sha256 ns minor major uticks sticks rss_kib bytes refused digest columns",
    )
    fc, raw = ledger(
        D / "columns.tsv",
        "case layout place n m root strips bands literals long_count long_bytes bytes file_sha256 data_sha256",
    )
    with fd, fc:
        fingerprints = {}
        seen = {}
        for i, (name, _, size, _) in enumerate(
            sorted(inputs, key=lambda x: WIKI.index(x[0]) if x[0] in WIKI else 3)
        ):
            for layout in "DJ" if i % 2 == 0 else "JD":
                modes = ["direct"] + (
                    ["grow", "limited", "refuse"]
                    if name in ("text", "runs", "wikidata-h06")
                    else []
                )
                for mode in modes:
                    out = w / "dumps" / name / mode / layout
                    out.mkdir(parents=True)
                    fields = launch(
                        w, layout, fixtures / (name + ".bz2"), fixtures / name, mode, out
                    ).split()
                    assert len(fields) == 9 and fields[6] == size and fields[8] == digest[name], (
                        name,
                        fields,
                    )
                    assert int(fields[7]) == int(mode in ("limited", "refuse"))
                    files = sorted(out.glob("*.ranks"))
                    rows.writerow([name, layout, mode, sha(exe(w, layout)), *fields, len(files)])
                    print(name, layout, mode, size, fields[8], len(files), flush=True)
                    if mode != "direct":
                        continue
                    if name in WIKI:
                        assert not list(out.glob("*.mass"))
                    for file in files:
                        data = file.read_bytes()
                        k, n, m, root, u, b, lit, lc, lb = header = struct.unpack_from("<9I", data)
                        assert k == int(file.stem) and len(data) == 36 + 1024 + 12 * u + m
                        fingerprint = hashlib.sha256(data[4:]).hexdigest()
                        assert fingerprints.setdefault((name, k), fingerprint) == fingerprint
                        if name in WIKI:
                            key = ("wikidata-x4" if name == "wikidata" else name, layout, k)
                            old = prior[key]
                            assert [n, m, b, lit, lc, lb] == [
                                int(old[t])
                                for t in "bytes m bands literals longs long_bytes".split()
                            ]
                            if name == "wikidata-x4":
                                assert seen.setdefault(k % 431, fingerprint) == fingerprint
                            if name == "wikidata":
                                assert seen[k] == fingerprint
                        raw.writerow([name, layout, *header, len(data), sha(file), fingerprint])
                    if name in WIKI:
                        assert len(files) == dict(zip(WIKI, (928, 232, 136)))[name]
    print(
        "Every valid output agrees byte for byte, every eligible header agrees with C4", flush=True
    )


def disconnected(t):
    """Independently check the graph mass deficit with the complete stable LF."""
    place, kept, n = map(int, t.read_text().split())
    data = t.with_suffix(".ranks").read_bytes()
    p, size, m, mark, u, *_ = struct.unpack_from("<9I", data)
    assert (p, size) == (place, n)
    hist = struct.unpack_from("<256I", data, 36)
    cur = [sum(hist[:i]) for i in range(256)]
    column = bytearray(n)
    thick = bytearray(n)
    for x, _, w in struct.iter_unpack("<3I", data[1060 : 1060 + 12 * u]):
        d = w >> 8
        column[x : x + d] = bytes([w & 255]) * d
        thick[x : x + d] = bytes([1]) * d
    thin = iter(data[1060 + 12 * u :])
    lf = []
    for i in range(n):
        a = column[i] if thick[i] else next(thin)
        lf.append(cur[a])
        cur[a] += 1
    assert next(thin, None) is None and cur == [sum(hist[: i + 1]) for i in range(256)]
    seen = bytearray(n)
    cycles = []
    for phase in (0, 1):
        for i, isthick in enumerate(thick):
            if phase != isthick or seen[i]:
                continue
            x = i
            length = 0
            while not seen[x]:
                assert phase == 0 or thick[x]
                seen[x] = 1
                x = lf[x]
                length += 1
            assert x == i
            if phase:
                cycles.append(length)
        if not phase:
            assert sum(seen) == kept
    assert sum(cycles) == n - kept
    from collections import Counter

    return f"{place}/{kept}/{n}/" + ",".join(
        f"{length}x{count}" for length, count in sorted(Counter(cycles).items())
    )


def errors(w, fixtures):
    """Repeat all prior cases and independently count any missing LF cycles."""
    path = pinned(w)
    sys.path.insert(0, str(path))
    import errors as earlier

    expected = {}
    for r in read(path / "data/errors-base.tsv"):
        assert expected.setdefault(r["case"], (r["sha256"], r["result"])) == (
            r["sha256"],
            r["result"],
        )
    fd, rows = ledger(D / "parity.tsv", "case sha256 layout mode result missing_cycles")
    with fd, tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        z = d / "t.bz2"
        good = d / "bytes"
        for name, content in earlier.cases((fixtures / "wikidata.bz2").read_bytes()):
            z.write_bytes(content)
            h = sha(z)
            h0, result = expected.pop(name)
            assert h == h0
            ref = None
            if result.startswith("OK "):
                good.write_bytes(bz2.decompress(content))
                ref = good
            for layout in "DJ":
                folder = d / name / layout
                folder.mkdir(parents=True)
                v = launch(w, layout, z, ref, "direct", folder)
                mass = "|".join(disconnected(t) for t in sorted(folder.glob("*.mass"))) or "-"
                if not v.startswith("ERROR"):
                    assert len(v.split()) == 9 and ref is not None
                    v = "OK " + v.split()[6] + " " + v.split()[8]
                assert v == result, (name, layout, v, result)
                rows.writerow([name, h, layout, "direct", v, mass])
        assert not expected
    print("Both observers match the 93 frozen result strings", flush=True)


if __name__ == "__main__":
    work, inputs = map(lambda x: Path(x).resolve(), sys.argv[1:3])
    {"valid": valid, "errors": errors}[sys.argv[3]](work, inputs)
