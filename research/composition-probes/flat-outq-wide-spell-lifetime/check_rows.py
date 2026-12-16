"""Check completeness and output proofs only. The timing grid is invalid."""
import csv
from datetime import datetime
from hashlib import sha256
from pathlib import Path

from direct import ARMS, OUTPUT
from screen import FIELDS, GRID, grid

BASE = Path(__file__).parent / "results"


def combined(first, second):
    return (BASE / f"direct-{first}.txt").read_text() + (BASE / f"direct-{second}.txt").read_text()


def check():
    path = BASE / "direct.tsv"
    digest = sha256(path.read_bytes()).hexdigest()
    for name in ("collected", "invalidation"):
        assert digest in (BASE / f"direct-{name}.txt").read_text()

    proofs = set(combined("four", "lifetime").splitlines())
    binaries = {}
    for line in combined("builds", "candidates").splitlines():
        arm, label, binary = line.split()
        assert label == "binary" and arm not in binaries
        binaries[arm] = binary
    assert set(binaries) == set(ARMS)
    assert len(set(binaries.values())) == len(ARMS)

    after = datetime.fromisoformat("2026-12-16T15:05:38+00:00")
    before = datetime.fromisoformat("2026-12-16T15:19:10+00:00")
    with path.open() as f:
        reader = csv.DictReader(f, delimiter="\t")
        assert tuple(reader.fieldnames) == FIELDS
        rows = list(reader)

    for (route, r, arm), row in zip(grid(), rows, strict=True):
        assert (row["route"], int(row["round"]), row["arm"]) == (route, r, arm)
        now = datetime.fromisoformat(row["utc"])
        assert after < now < before
        after = now
        data, width, size, fold, _ = GRID[route]
        assert row["binary"] == binaries[arm]
        assert f"{route} {arm} {binaries[arm]} {width} {OUTPUT[data]}" in proofs
        assert (int(row["width"]), int(row["bytes"]), row["fold"]) == (width, size, fold)
        assert 0 < float(row["api_ms"]) <= float(row["wall_ms"])
        cpu = float(row["user_ms"]) + float(row["sys_ms"])
        assert abs(float(row["cpu_ms"]) - cpu) < 1e-6
        for field in ("majflt", "minflt", "nvcsw", "nivcsw", "rss_kib"):
            assert int(row[field]) >= 0
    print("Rows", len(rows), "SHA-256", digest)
    print("First start", rows[0]["utc"], "final start", rows[-1]["utc"])
    print("Order, proofs, widths, lengths, folds, time accounting and cutoff OK.")
    print("INVALID timing grid. No performance comparison.")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable assertions")
    check()
