"""Untimed cross-check of package size on C4, before and after RLE1."""

import itertools
import subprocess
import sys
from pathlib import Path

from collect import binary, sha
from evidence import TARGET, D, read, tsv
from timeline import LENGTHS, REF

FIELDS = "place edited bytes m bands free roots longs long_bytes literals zeros".split()


def count(work, inputs, dest):
    result = []
    for name in (TARGET, "wikidata-h06"):
        for layout in "DJ":
            exe = binary(work, "census", layout)
            cmd = [str(exe), str(inputs / (name + ".bz2")), "4", "direct", str(inputs / name)]
            call = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
            if call.returncode:
                raise ValueError((name, layout, call.returncode, call.stderr[-800:]))
            fields = call.stdout.split()
            assert (
                len(fields) == 9
                and int(fields[6]) == sum(LENGTHS[name].values())
                and fields[7] == "0"
            )
            lines = []
            for line in call.stderr.splitlines():
                head, *args = line.split()
                assert head == "COUNT" and len(args) == len(FIELDS)
                lines.append(dict(zip(FIELDS, map(int, args))))
            print(name, layout, sha(exe), fields[6], fields[8], len(lines), flush=True)
            result.extend(
                dict(case=name, layout=layout, **x)
                for x in sorted(lines, key=lambda x: (x["place"], x["edited"]))
            )
    tsv(dest, result)


def validate(dest):
    data = read(dest)

    # Exact DP vs greedy prefixes and suffixes on arbitrary sequences of the two kinds.
    def greedy(seq):
        n = l = q = 0
        for k, v in enumerate(seq):
            if k == 0 or q + v > 1 or l + 1 - v + 2 * (q + v) > 5:
                n += 1
                l = q = 0
            l += 1 - v
            q += v
        return n

    for size in range(14):
        for seq in itertools.product([0, 1], repeat=size):
            best = [0]
            for e in range(1, size + 1):
                best.append(
                    1
                    + min(
                        best[j]
                        for j in range(max(0, e - 5), e)
                        if sum(seq[j:e]) <= 1 and e - j + sum(seq[j:e]) <= 5
                    )
                )
            assert best[-1] == greedy(seq) == greedy(seq[::-1])
    print("DP, prefix and suffix counts agree on all 16,383 binary sequences up to 13 symbols")
    for name in (TARGET, "wikidata-h06"):
        prints = "bytes m bands free roots longs long_bytes literals zeros".split()

        def rows(layout, edit):
            return [
                {k: int(r[k]) for k in FIELDS}
                for r in data
                if r["case"] == name and r["layout"] == layout and int(r["edited"]) == edit
            ]

        reference = REF[name]
        for edit in (0, 1):
            a = rows("D", edit)
            assert a == rows("J", edit)
            assert [r["place"] for r in a] == sorted(reference)
            for r in a:
                g = reference[r["place"]]
                assert r["m"] == g["m"] and r["bytes"] == (
                    LENGTHS[name][r["place"]] if edit else g["n"]
                )
                assert 96 <= r["free"] <= r["roots"] <= r["m"]
                assert 0 <= r["longs"] <= r["m"] - r["literals"]
            print(name, "edited", edit, "blocks", len(a))
            for k in prints:
                print(f"{k:12}", sum(r[k] for r in a), end=" ")
                if k in ("bands", "free", "roots", "longs"):
                    print(
                        "differing blocks vs prior",
                        sum(r[k] != reference[r["place"]][k] for r in a),
                        "net",
                        sum(r[k] - reference[r["place"]][k] for r in a),
                    )
                else:
                    print()
        for key in prints:
            pairs = list(zip(rows("D", 0), rows("D", 1)))
            diff = sum(a[key] != b[key] for a, b in pairs)
            if diff:
                print("RLE1 change", key, diff, "blocks", sum(b[key] - a[key] for a, b in pairs))
    assert len(data) == 4 * sum(len(REF[name]) for name in (TARGET, "wikidata-h06"))


if __name__ == "__main__":
    if len(sys.argv) > 1:
        count(Path(sys.argv[1]), Path(sys.argv[2]), D / "census.tsv")
    validate(D / "census.tsv")
