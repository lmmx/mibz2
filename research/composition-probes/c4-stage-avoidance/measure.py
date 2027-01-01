"""Untimed count on every observed rank block. Preserve one trace per distinct input position."""

import lzma
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from record import WIKI, D, ledger, pinned, read, sha


def collect(w, fixtures):
    """Check all six census passes and archive the distinct traces losslessly."""
    lengths = read(pinned(w) / "data/lengths.tsv")
    heads = {
        (r["case"], r["layout"], int(r["place"])): r
        for r in read(D / "columns.tsv")
        if r["case"] in WIKI
    }
    for name in WIKI:
        blocks = [r for r in lengths if r["corpus"] == name]
        assert [int(r["block"]) for r in blocks] == list(range(len(blocks)))
        (w / (name + ".lengths")).write_text("".join(r["bytes"] + "\n" for r in blocks))

    def worker(name, layout):
        label = name + "-" + layout
        dst = w / (label + "-orbits")
        tsv = w / ("metrics-" + label + ".tsv")
        with tsv.open("x") as out:
            subprocess.run(
                [
                    w / "geometry",
                    w / (name + ".lengths"),
                    w / "dumps" / name / "direct" / layout,
                    fixtures / name,
                    dst,
                ],
                check=True,
                stdout=out,
            )
        rows = read(tsv)
        for row in rows:
            k = int(row["place"])
            h = heads.pop((name, layout, k))
            for key in ("n", "m", "strips"):
                assert h[key] == row[key]
            assert int(h["m"]) - int(h["literals"]) == int(row["crossings"])
            assert (int(row["long_visits"]), int(row["long_visits"]) + int(row["long_mass"])) == (
                int(h["long_count"]),
                int(h["long_bytes"]),
            )
            path = dst / f"{k:05}.bin"
            assert path.stat().st_size == 40 * int(row["groups"])
            row["family_sha256"] = sha(path)
        print(
            label,
            len(rows),
            *[
                key + "=" + str(sum(int(r[key]) for r in rows))
                for key in ("groups", "steps", "crossings", "area", "pairs")
            ],
            flush=True,
        )
        return rows

    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = {
            (name, layout): pool.submit(worker, name, layout) for name in WIKI for layout in "DJ"
        }
        rows = {key: t.result() for key, t in tasks.items()}
    assert not heads
    fd, writer = ledger(D / "geometry.tsv", "case layout " + " ".join(next(iter(rows.values()))[0]))
    with fd:
        x1 = {int(r["place"]): r for r in rows["wikidata", "D"]}
        for name in WIKI:
            assert rows[name, "D"] == rows[name, "J"]
            for layout in "DJ":
                for r in rows[name, layout]:
                    if name == "wikidata-x4":
                        s = x1[int(r["place"]) % 431]
                        assert {**s, "place": r["place"]} == r
                    writer.writerow([name, layout, *r.values()])
            if name != "wikidata-x4":
                with lzma.open(D / (name + ".xz"), "xb", preset=4) as out:
                    for r in rows[name, "D"]:
                        out.write(
                            (w / (name + "-D-orbits") / f"{int(r['place']):05}.bin").read_bytes()
                        )
    print(
        "Full agreement across layouts and copies, checked against released geometry and reference output."
    )


if __name__ == "__main__":
    collect(*map(lambda t: Path(t).resolve(), sys.argv[1:]))
