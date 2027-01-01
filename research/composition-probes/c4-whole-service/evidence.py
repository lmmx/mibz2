"""Re-extract pinned measurements and graph counts. No hardware or network calls."""

import csv
import hashlib
import io
import json
import statistics
import subprocess
import sys
import tarfile
from pathlib import Path

P = Path(__file__).resolve().parent
D = P / "data"
ROOT = P.parents[2]
OLD = "1812689a95111c8b0d23be76f0966479d05539f1"
BASE = "f08bbb9ce5a356815563b69ca782af39efb44417"
TARGET = "wikidata-x4"
CAL = "research/cost-map/calibrations/v0.5.42/calibration.json"
HIST = "bench/release-decode-parallel-x4/20261231T122116Z-62ef186e959f/"
PRIOR = "research/composition-probes/worker-return-cost/data/"


def source(rev, name):
    return subprocess.check_output(["git", "show", rev + ":" + name], cwd=ROOT)


def tsv(path, items):
    items = list(items)
    with path.open("w") as f:
        w = csv.DictWriter(f, list(items[0]), delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(items)


def read(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def extract(dest):
    dest.mkdir(exist_ok=True, parents=True)
    model = json.loads(source(BASE, CAL))
    assert model["commit"] == "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
    whole = model["modes"]["whole"]
    assert whole["threads"] == 10 and whole["file"] == "x4"
    (dest / "whole.json").write_text(json.dumps(whole, indent=1) + "\n")
    history = source(BASE, HIST + "evidence.tar.gz")
    assert (
        hashlib.sha256(history).hexdigest()
        == json.loads(source(BASE, HIST + "source.json"))["sidecar"]
    )
    with tarfile.open(fileobj=io.BytesIO(history)) as tar:
        f = tar.extractfile("decode-parallel-20261231T122123Z/runs.jsonl")
        rows = [json.loads(line) for line in f]
    keep = []
    for r in rows:
        if r["arm"] == "mibz2-whole" and r["corpus"] == TARGET:
            assert r["out"] == 838800784 and r["hash"] == "0bb184f44d120804"
            keep.append(
                {
                    k: r[k]
                    for k in ("round", "threads", "api_s", "cpu", "wall", "rss_kb", "hash", "out")
                }
            )
    assert len(keep) == 24
    tsv(dest / "release.tsv", keep)
    for name in ("inputs.tsv", "counts.tsv", "lengths.tsv", "price.tsv"):
        (dest / name).write_bytes(source(OLD, PRIOR + name))
    graph = list(
        csv.DictReader(io.StringIO(source(OLD, PRIOR + "graphs.tsv").decode()), delimiter="\t")
    )
    cols = "case place n m bands probes free roots longs".split()

    def select(layout):
        return [
            {k: r[k] for k in cols}
            for r in graph
            if r["accepted"] == "true"
            and r["layout"] == layout
            and r["case"] in ("wikidata", TARGET, "wikidata-h06")
        ]

    assert select("D") == select("J")
    tsv(dest / "visits.tsv", select("D"))


def prices(d):
    cal = json.loads((d / "whole.json").read_text())
    stages = cal["stages"]

    def user(*names):
        return sum(stages[k]["cpu_ms"] - stages[k]["kernel_ms"] for k in names)

    def kernel(*names):
        return sum(stages[k]["kernel_ms"] for k in names)

    s = cal["wall_ms"]
    endpoint = 838800784 / 1e7
    x = read(d / "release.tsv")
    print("History (api_ms) and 0.5.42 physical calibration, separately")
    for w in ("10", "20"):
        ms = statistics.median(float(r["api_s"]) * 1e3 for r in x if r["threads"] == w)
        print(w, round(ms, 4), round(838.800784 / ms, 4))
    print("Wall", s, "CPU", cal["cpu_ms"], "slack", s - cal["cpu_ms"] / 10, "target", endpoint)
    discount = 0.8359
    need = (s - endpoint) * 10 / discount
    gate = 0.05 * s * 10 / discount
    print("Gross core ms needed for target", round(need, 4), "for 5%", round(gate, 4))
    cases = {
        "joined + Huffman": user("joined_front", "huffman_scan", "mtf_rle2"),
        "unfused rank + pass1": user("rank_front", "pass1"),
        "induction": user("induction"),
        "wire": user("wiring"),
        "construction excluding joint": user("induction", "wiring", "rank_front", "pass1"),
        "chase user": user("chase_or_walk"),
        "spell user": user("spelling"),
        "RLE1 + CRC": user("rle1", "crc"),
        "output kernel proxy": kernel("spelling", "chase_or_walk"),
        "magic scan": user("magic_scan"),
    }
    print(
        "Hypothetical single removals. Core ms, adjusted wall ms, fractions required for target and 5%"
    )
    for name, n in cases.items():
        print(f"{name:32} {n:7.2f} {n * discount / 10:6.2f} {need / n:7.3f} {gate / n:7.3f}")
    counts = [r for r in read(d / "counts.tsv") if r["corpus"] == TARGET and r["layout"] == "D"][0]
    visits = [r for r in read(d / "visits.tsv") if r["case"] == TARGET]
    for k in ("m", "n", "bands", "longs", "roots", "free", "probes"):
        assert sum(int(r[k]) for r in visits) == int(counts[k])
    m = int(counts["m"])
    ghz = cal["ghz"]
    fixed = int(counts["longs"]) * 8.685 * 5.3 / ghz / 1e6
    print("LONG reference core ms", round(fixed, 4))
    print(
        "Packet scenario, fraction removed, core ms, wall ms naive, adjusted, GB/s, cycles/original source left for 5%, 10%, 10GB/s"
    )
    for packet in ("roots", "free"):
        for keep in (True, False):
            frac = 1 - int(counts[packet]) / m
            gain = frac * (user("chase_or_walk", "spelling") - keep * fixed)

            def cycles(allowance):
                return (gain - allowance) * 1e6 * ghz / m

            print(
                packet,
                "fixed" if keep else "scale",
                *(
                    round(v, 5)
                    for v in (
                        frac,
                        gain,
                        gain / 10,
                        gain / 10 * discount,
                        838.800784 / (s - gain / 10 * discount),
                        cycles(gate),
                        cycles(2 * gate),
                        cycles(need),
                    )
                ),
            )
    print(
        "Earlier stream service gift ×4, same absolute gross savings before and after attenuation"
    )
    gift = 4 * float(read(d / "price.tsv")[0]["gross_ms"])
    print(round(gift / 10, 4), round(discount * gift / 10, 4))
    print("Per-source cycles at current price / 5% saving")
    for k, n in cases.items():
        if k in ("induction", "wire", "chase user", "spell user"):
            print(k, round(n * 1e6 * ghz / m, 3), round(gate * 1e6 * ghz / m, 3))


if __name__ == "__main__":
    if len(sys.argv) > 1:
        extract(Path(sys.argv[1]))
    else:
        prices(D)
