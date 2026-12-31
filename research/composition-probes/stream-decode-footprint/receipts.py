"""Reproduce the physical reference. Verify outer bundles and every completed batch."""
import csv
import io
import json
import subprocess
import tarfile
from collections import defaultdict
from hashlib import sha256
from pathlib import Path
from statistics import median

from stage import BASE, HERE, ROOT

REF = "cb773e76297ebe296165fe60d101d5a516e84433"
OLD = "7cd5ba61c667f8ca0e67d969c1356f7a295a3368"
RES = HERE / "results"


def bundle(name, keys):
    def fetch(suffix):
        return subprocess.check_output(["git", "show", REF + ":" + name + ".tar.gz" + suffix], cwd=ROOT)

    data = fetch("")
    digest = sha256(data).hexdigest()
    assert fetch(".sha256").decode().split()[0] == digest
    print(digest, name + ".tar.gz")
    with tarfile.open(mode="r:gz", fileobj=io.BytesIO(data)) as t:
        entries = {Path(m.name).name: t.extractfile(m).read() for m in t
                   if m.isfile() and Path(m.name).name in keys}
    assert set(entries) == set(keys)
    return entries


def read_batches():
    base = "bench-streaming-8gbs-i9/20261231T115221Z-7cd5ba61c667-batch-0003"
    names = [f"batch-{i:04d}" for i in range(4)]
    entries = bundle(base, ["completeness.json", "identity.json", "roles.json"] +
                     [n + ext for n in names for ext in (".json", ".sha256")])
    manifest, identity = (json.loads(entries[key + ".json"]) for key in ("completeness", "identity"))
    assert manifest["completeness"] == "final" and manifest["batches"] == 4
    assert identity["affinity"] == list(range(20)) and identity["pin"] == OLD
    assert manifest["registration"] == identity["registration"]
    seen = set()
    for i, stem in enumerate(names):
        data = entries[stem + ".json"]
        assert sha256(data).hexdigest() == entries[stem + ".sha256"].decode().strip()
        d = json.loads(data)
        assert d["index"] == i and d["identity"] == identity and len(d["samples"]) == 1152
        for s in d["samples"]:
            arm = s["arm"].split("@")[0]
            file = Path(s["file"]).stem
            k = (file, arm, s["round"])
            assert k not in seen and s["threads"] == 10 and s["termination"] == "success"
            seen.add(k)
            yield ("4199-all20", file, arm), s
    assert len(seen) == 4608


def scaling():
    for name in ("in-memory-20261231T122630Z", "run-20261231T130209Z"):
        data = bundle("release-scaling/" + name, ["runs.jsonl"])
        for r in map(json.loads, data["runs.jsonl"].splitlines()):
            if (r["threads"] != 10 or r["corpus"] != "wikidata"
                    or "@" in r["arm"] or not r["arm"].startswith("mibz2")):
                continue
            assert r["cpus"] == "0,1,2,3,4,5,6,7,8,9" and r["termination"] == "success"
            yield ("release-cpus0-9", "wikidata", r["arm"]), r


def table(file, header, rows):
    with (RES / file).open("w") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(header.split())
        writer.writerows(["-" if str(v) == "" else v for v in row] for row in rows)


def calls():
    groups = defaultdict(list)
    hashes = defaultdict(set)
    for key, sample in [*read_batches(), *scaling()]:
        groups[key].append(sample)
        hashes[key[1]].add(sample["hash"])
    assert all(len(h) == 1 for h in hashes.values())
    entries = []
    for key, rows in sorted(groups.items()):
        assert len(rows) == (128 if key[0].startswith("4199") else 10)

        def med(e):
            return f"{median(map(e, rows)):.4f}"

        entries.append([*key, len(rows), med(lambda r: r["wall"] * 1000),
                        med(lambda r: r["cpu"] * 1000), med(lambda r: r["last_byte_s"] * 1000),
                        med(lambda r: (r["last_byte_s"] - r.get("read_s", 0)) * 1000),
                        med(lambda r: r["cpu"] / r["wall"]), med(lambda r: r["rss_kb"] / 1024),
                        rows[0]["hash"]])
    table("physical.tsv", "source corpus arm n wall_ms cpu_ms last_ms last_less_read_ms cpu_per_wall rss_mib hash", entries)


def calibration():
    data = bundle("recalibrate-model/run-20261231T132505Z", ["calibration.json", "counts.json"])
    c = json.loads(data["calibration.json"])
    assert c["commit"] == BASE and json.loads(data["counts.json"])["x1"]["out"] == 209700196
    entries = []
    for name in ["stream", "memory"]:
        mode = c["modes"][name]
        assert mode["threads"] == 10 and "x4" in mode["file"]
        print(name, mode["wall_ms"], mode["cpu_ms"], mode["ghz"], mode["roles"])
        for stage, s in mode["stages"].items():
            u = mode["counters"].get(stage, {})
            entries.append([name, stage, *[f"{x / 4:.4f}" for x in
                          (s["cpu_ms"], *s["cpu_ms_interval"], s["kernel_ms"])],
                          *[f"{u[k]:.3f}" if k in u else "" for k in
                            ("ipc", "be_bound_pct", "fe_bound_pct", "bad_spec_pct")],
                          f"{u['branch_misses']/4:.0f}" if "branch_misses" in u else ""])
    table("stages.tsv", "diagnostic stage x1_work_ms lo hi kernel_ms ipc be_pct fe_pct bad_spec_pct branch_misses", entries)


if __name__ == "__main__":
    RES.mkdir(exist_ok=True)
    calls()
    calibration()
