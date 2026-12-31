"""One independent process per public Read. Keep every row, including the warmups."""
import csv
import json
import random
import subprocess
import sys
from pathlib import Path

from receipts import RES
from stage import ROOT
from verify import checksum


def design(keys):
    seed = random.Random(4219)
    cells = {}
    for layout in ("D", "J"):
        for corpus in keys:
            primary = corpus in ("wikidata", "text")
            cells[layout, corpus, 10] = 32 if primary else 8
            if primary:
                cells[layout, corpus, 4] = 16
    groups = [(cell, i) for cell, n in cells.items() for i in range(n//2)]
    seed.shuffle(groups)
    warm = list(cells)
    seed.shuffle(warm)
    for cell in warm:
        yield cell, -1, seed.getrandbits(1)
    for cell, i in groups:
        even = seed.getrandbits(1)
        yield cell, 2*i, even
        yield cell, 2*i+1, 1-even


def main(w, name):
    assert (RES / (name+"-exact.tsv")).is_file()
    with (RES / (name+"-builds.tsv")).open() as f:
        for b in csv.DictReader(f, delimiter="\t"):
            assert checksum(w/"bin"/b["arm"]) == b["ab_sha256"]
    inputs = {}
    for line in (RES/"inputs.tsv").read_text().splitlines():
        key, digest, n, _ = line.split("\t")
        src = w/"corpus"/(key+".bz2")
        assert checksum(src) == digest
        inputs[key] = (src, int(n))
    hashes = {}
    with (RES/"physical.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            hashes[r["corpus"]] = r["hash"]
    rows = list(design(inputs))
    # Fail closed if a run exists. Do not replace a stopped schedule.
    with (w / f"{name}-runs.tsv").open("x", buffering=1) as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        metrics = "wall last_byte_s cpu rss_kb out hash runq_s sampler_s threads_busy".split()
        writer.writerow(["order", "layout", "corpus", "threads", "round", "position", "arm", *metrics])
        for i, ((layout, key, threads), rnd, orientation) in enumerate(rows):
            src, n = inputs[key]
            pair = ["base", name]
            if orientation:
                pair.reverse()
            for position, arm in enumerate(pair):
                exe = w/"bin"/(arm+"-"+layout)
                arg = [exe, "child", "mibz2", str(threads), src]
                p = subprocess.run(arg, cwd=ROOT, check=True, capture_output=True, timeout=120)
                r = json.loads(p.stdout)
                assert r["schema"] == "ab-child/2" and not r["err"] and r["err_kind"] is None
                assert r["hash"] == hashes[key] and r["out"] == n, (key, r)
                assert all(r[v] > 0 for v in ["wall", "last_byte_s", "cpu", "rss_kb"])
                writer.writerow([i, layout, key, threads, rnd, position, arm, *(r[v] for v in metrics)])
            if i % 20 == 0 or i+1 == len(rows):
                print(i+1, "of", len(rows), "paired rounds", flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2])
