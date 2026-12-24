"""Compare the two independently registered covers on the same block IDs."""

import csv
import sys


def read(path):
    with open(path) as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def main(rows_path, parse_path):
    union = [r for r in read(rows_path) if r["arm"] == "union"]
    parse = read(parse_path)
    if len(union) != 233 or [r["block"] for r in union] != [r["block"] for r in parse]:
        raise ValueError("mismatched input ledgers")
    split = [[], []]
    for i, (u, p) in enumerate(zip(union, parse)):
        bits = [int(p[f"w{j:02d}"]) for j in range(32)]
        successes = sum(bits)
        a, b = int(u["pair_windows"]), successes
        if (
            set(bits) - {0, 1}
            or successes != int(p["certified"])
            or max(0, b - 16) != int(p["after_16_cuts"])
            or u["lap"] != p["lap"]
        ):
            raise ValueError("invalid diagnostic row " + p["block"])
        split[i >= 117].append((a, b))
    print(
        "sample\tvisits\tparse_windows\tparse_visits_gt16\tparse_after_cuts"
        "\teither_visits_gt16\tmax_after_cuts"
    )
    for name, rows, copies in [
        ("first117", split[0], 1),
        ("remaining116", split[1], 1),
        ("x1", sum(split, []), 1),
        ("x4", sum(split, []), 4),
    ]:
        values = [
            len(rows),
            sum(b for a, b in rows),
            sum(b > 16 for a, b in rows),
            sum(max(0, b - 16) for a, b in rows),
            sum(max(a, b) > 16 for a, b in rows),
            sum(max(0, max(a, b) - 16) for a, b in rows),
        ]
        print(name, *(copies * value for value in values), sep="\t")


if __name__ == "__main__":
    main(*sys.argv[1:])
