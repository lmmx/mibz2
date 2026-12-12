"""Offline recheck of the registered score and the separate delivery diagnostics."""
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import statistics
import subprocess
import sys
import tarfile
import tempfile

pin = "3acd4f7f594d89ae4105f8dbb266320b400c1ae8"
commit = sys.argv[1] if len(sys.argv) > 1 else "c67a58d1142631f8c9e1113fb68e629b09bf7562"
receipt_parent = "receipts/bench-island-loans-i9"
probe = "research/composition-probes/island-loans-i9"


def git(*args):
    return subprocess.check_output(["git", *args])


def fetch(path, ref=commit):
    return git("show", ref + ":" + path)


def lines(directory, name):
    return [json.loads(x) for x in (directory / name).read_text().splitlines()]


def delta(row):
    return (row["ns"] - row["wait"]) / 1e6


def summary(v):
    v = sorted(v)
    assert len(v) == 12
    return " ".join(f"{x:.5f}" for x in (statistics.median(v), v[2], v[9]))


def units(sample):
    scale = {"": 64, "B": 1, "KiB": 1024, "MiB": 2**20, "GiB": 2**30}
    values = {}
    for line in sample["perf"].splitlines():
        fields = [x.strip() for x in line.split(",")]
        if len(fields) >= 3 and fields[2] in (
            "uncore_imc/data_reads/", "uncore_imc/data_writes/"
        ):
            assert float(fields[4]) == 100 and fields[2] not in values
            values[fields[2]] = float(fields[0]) * scale[fields[1]]
    assert len(values) == 2
    return [values[k] for k in sorted(values)]


paths = git("ls-tree", "--full-tree", "-r", "--name-only", commit, receipt_parent).decode().splitlines()
paths = [x for x in paths if x.endswith(pin[:12] + "/ended.json")]
assert len(paths) == 1, paths
receipt = paths[0].rsplit("/", 1)[0]
s, e, t = (json.loads(fetch(receipt + "/" + event + ".json"))
           for event in ("started", "evidence", "ended"))
assert t["pin"] == s["pin"] == pin and t["exit"] == 0 and t["outcome"] == "passed"
assert t["attempt"] == s["attempt"] == e["attempt"] == receipt.split("/", 1)[1]
archive = fetch(e["bundle"], e["evidence_commit"])
sha = hashlib.sha256(archive).hexdigest()
assert sha == "dc31b3fe8a0bcac3ebd59ea35d605fff3f85e6471f1b1436840f2f89dc2f40f3"
assert len(archive) == e["size"] and sha == e["sha256"]
assert fetch(e["bundle"] + ".sha256", e["evidence_commit"]).decode().split()[0] == sha
print(receipt, pin, e["evidence_commit"], e["bundle"], sha, sep="\n")
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp) / probe
    folder = root / Path(e["run"]).name
    folder.mkdir(parents=True)
    with tarfile.open(mode="r:gz", fileobj=io.BytesIO(archive)) as tg:
        for item in tg.getmembers():
            name = PurePosixPath(item.name)
            assert item.isfile() and len(name.parts) == 2 and name.parts[0] == folder.name
            assert name.name not in ("..", ".") and not (folder / name.name).exists()
            (folder / name.name).write_bytes(tg.extractfile(item).read())
    for f in ("commit.txt", "complete"):
        assert (folder / f).read_text().strip() == pin
    (root / "physical.py").write_bytes(fetch(probe + "/physical.py", pin))
    score = subprocess.check_output(["python3", "-B", root / "physical.py", "score", folder])
    assert score == (folder / "outcome.txt").read_bytes()
    assert e["outcome"] == score.decode().splitlines()[0]
    for line in (folder / "console.log").read_text().splitlines():
        if line.startswith(("arm=", "x1 supply")):
            print(line)
    print(score.decode(), end="")
    wall = lines(folder, "wall.jsonl")
    imc = lines(folder, "imc.jsonl") if b"repeated IMC GB" in score else []
assert len(wall) == 96 and all(x["bytes"] == 838800784 and x["fold"] == 2207528678264994632 for x in wall)
by = {a: [r for r in wall if r["arm"] == a] for a in "RBIGCPFS"}
print("arm wall_minus_receive_wait_ms median third tenth | loan_capacity | temp_capacity")
for a, v in by.items():
    print(a, summary([delta(r) for r in v]), sorted(set(r["loans"] for r in v)),
          sorted(set(r["temp"] for r in v)))
print("a-b wall, receive and complement differences in ms, each median third tenth")
for a, b in ("IP", "IG", "IC", "GP", "CP", "RP", "BP", "SP", "FP"):
    z = list(zip(by[a], by[b]))
    assert all(x["round"] == y["round"] for x, y in z)
    print(a + "-" + b,
          summary([(x["ns"] - y["ns"]) / 1e6 for x, y in z]),
          summary([(x["wait"] - y["wait"]) / 1e6 for x, y in z]),
          summary([delta(x) - delta(y) for x, y in z]))
print("IMC arm round idle-corrected GB read write total | elapsed per call ms including handshake")
for x in imc:
    busy, idle = x["busy"], x["idle"]
    ratio = busy["seconds"] / idle["seconds"]
    r, w = [(a - b * ratio) / 8e9 for a, b in zip(units(busy), units(idle))]
    print(x["arm"], x["round"], *(f"{y:.6f}" for y in (r, w, r + w, busy["seconds"] * 125)))
