"""Exercise the scorer on generated metadata. No observations from this check enter the study."""

import contextlib
import csv
import io
from pathlib import Path
import tempfile

import score


def report(rows, file):
    """Capture the actual replay including the descriptive flags."""
    with file.open("w") as f:
        wr = csv.writer(f, delimiter="\t", lineterminator="\n")
        wr.writerow(
            "input request round position arm wall_ns threads bytes ticks faults rss_kib".split()
        )
        wr.writerows(rows)
    s = io.StringIO()
    with contextlib.redirect_stdout(s):
        score.main(file)
    return s.getvalue()


with tempfile.TemporaryDirectory() as tmp:
    file = Path(tmp) / "dummy.tsv"
    rows = []
    for label, w, i, j, arm in score.layout():
        v = 80 if arm == "strip" else 100
        rows.append([label, w, i, j, arm, v, int(w.lstrip("w")), score.SIZES[label], v, 100, v])
    assert "slower [] text w10 joint True text w10 memory True" in report(rows, file)
    assert "separate production comparison warranted" in report(rows, file)
    for part in (rows[:-1], rows + [rows[0]], rows[::-1]):
        try:
            report(part, file)
        except AssertionError:
            continue
        raise ValueError("accepted a broken order or count")
    for index, value in [(4, "bogus"), (5, 0), (6, 1), (7, 1), (8, -1), (9, 0), (10, 0)]:
        broken = rows[0].copy()
        broken[index] = value
        try:
            report([broken, *rows[1:]], file)
        except AssertionError:
            continue
        raise ValueError(("accepted a corrupt row", index))
    for r in rows:
        if r[0] == "text" and r[1] == "w10" and r[4] == "strip":
            r[5] = 100
    assert "separate production comparison warranted" in report(rows, file)  # memory only
    for r in rows:
        if r[0] == "text" and r[1] == "w10" and r[4] == "strip":
            r[10] = 100
    assert "stop without qualifying signal" in report(rows, file)
    for r in rows:
        if r[0] == "text" and r[1] == "w10" and r[4] == "strip":
            r[10] = 80
        if r[0] == "pattern" and r[4] == "strip":
            r[5] = 103
    assert "assess secondary losses" in report(rows, file)
    for r in rows:
        if r[0] == "text" and r[1] == "w10" and r[4] == "strip":
            r[5] = 103
    assert "stop on primary wall" in report(rows, file)
    for r in rows:
        if r[0] == "phase" and r[4] == "aa":
            r[5] = 111
    tail = report(rows, file).splitlines()[-1]
    assert "inconclusive A/A" in tail
    assert "text w10 joint False" in tail
    assert "('text', 'w10')" in tail
    assert "('phase', 'w10', 'wall_ns')" in tail
    print("Scorer checks passed on generated rows")
