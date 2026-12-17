"""Common I/O for untimed exactness and the finite paid trial."""
import csv
from hashlib import sha256
import os
from pathlib import Path
import subprocess as sp

from compile import HERE, ROOT, OUT, STAGE, ARMS, PIN

DATA = OUT / "data"
RESULTS = Path(os.environ.get("PLACEMENT_OUTPUT", HERE / "results"))
COUNTS = """bytes fold workers budget capacity api_ns wall_ns user system minor major
programs raw final tape peak_job peak_buffers declines""".split()
LEDGER = "buffers lists scratch fallback open dict metadata pre runs program bytes_at_join".split()


def read_rows(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def writer(f, fields):
    w = csv.DictWriter(f, fieldnames=fields, delimiter="\t", lineterminator="\n")
    w.writeheader()
    return w


def digest(path):
    with path.open("rb") as f:
        h = sha256()
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
        return h.hexdigest()


def inputs():
    return {name: (int(size), compressed, int(n), raw)
            for name, size, compressed, n, raw in (
                s.split() for s in (RESULTS / "inputs.txt").read_text().splitlines())}


def parse(line):
    fields = line.split()
    assert fields[0] == "ok", line
    return dict(zip(COUNTS, map(int, fields[1:]), strict=True))


def executable(arm):
    return (OUT if arm in ("S", "B") else STAGE) / (arm + ".exe")


def check(arm, mode, path):
    # Single short status line and one optional join ledger per invocation.
    cmd = [executable(arm), mode, "bytes", path]
    with sp.Popen(cmd, stderr=sp.PIPE, stdout=sp.PIPE) as p:
        h = sha256()
        for chunk in iter(lambda: p.stdout.read(1 << 20), b""):
            h.update(chunk)
        lines = p.stderr.read().decode().splitlines()
        assert p.wait() == 0, (cmd, lines)
    ledger = {}
    if lines and lines[0].startswith("ledger "):
        ledger = dict(zip(LEDGER, map(int, lines.pop(0).split()[1:]), strict=True))
    assert len(lines) == 1, (cmd, lines)
    return lines[0], h.hexdigest(), ledger
