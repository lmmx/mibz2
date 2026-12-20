"""Training-only R1 diagnostics at the original producer and consumer clock boundaries."""

from score import OUT
import argparse
import csv
from statistics import median


def compare(build):
    """Calculate paired incremental deltas and median ratios in the four-way rotation."""
    with (OUT / "counts.tsv").open() as f:
        training = [r for r in csv.DictReader(f, delimiter="\t") if int(r["m"])][:117]
    sizes = [sum(int(r[k]) for r in training) for k in ["dictionary_bytes", "tickets", "commit"]]
    with (OUT / f"R1-ablate-{build}.tsv").open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert len(rows) == 32
    times = {}
    for n, r in enumerate(rows):
        i, j = divmod(n, 4)
        a = (i % 4 + (j if i < 4 else 3 - j)) % 4
        assert (i, a) == (int(r["round"]), int(r["arm"]))
        times[i, a] = int(r["produce_ns"]), int(r["consume_ns"])
    lines = []
    for a, name in enumerate(("scan", "mark", "filter"), start=1):
        j = int(a > 1)
        dt = [times[i, a][j] - times[i, a - 1][j] for i in range(8)]
        rel = [times[i, a][j] / times[i, a - 1][j] for i in range(8)]
        lines.append(
            [
                build,
                name,
                str(sizes[a - 1]),
                f"{median(dt) / 1e6:.6f}",
                f"{median(dt) / sizes[a - 1]:.6f}",
                f"{median(rel):.6f}",
                str(sum(x > 0 for x in dt)),
            ]
        )
    return lines


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--check", action="store_true")
    args = p.parse_args()
    text = "build\tadded\tunits\tdelta_ms\tlocal_ns_per_unit\tratio\tlosses\n"
    for build in ("default", "jcc32"):
        for row in compare(build):
            text += "\t".join(row) + "\n"
    dest = OUT / "R1-ablate.tsv"
    if args.check:
        assert dest.read_text() == text
    else:
        dest.write_text(text)
    print(text, end="")
