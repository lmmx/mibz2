"""Re-extract physical prices and ordinary stock calls. No launcher or workstation access."""

import csv
import gzip
import io
import json
import subprocess
import tarfile
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
DATA = HERE / "data"
REF = "91401e83caeff46eb3c7bc073caee7bc6b1c5434"
HASHES = dict(x.split() for x in (DATA / "hashes.txt").read_text().splitlines())


def bundle(name, digest):
    raw = subprocess.check_output(["git", "show", REF + ":" + name + ".tar.gz"], cwd=HERE)
    assert sha256(raw).hexdigest() == digest
    with tarfile.open(mode="r:gz", fileobj=io.BytesIO(raw)) as f:
        return {Path(m.name).name: f.extractfile(m).read() for m in f if m.isfile()}


def stock(name, digest, n, rounds):
    b = bundle(name, digest)
    ident, manifest = (json.loads(b[k + ".json"]) for k in ["identity", "completeness"])
    assert ident["affinity"] == list(range(20)) and manifest["completeness"] == "final"
    assert manifest["batches"] == n and manifest["registration"] == ident["registration"]
    seen = set()
    for i in range(n):
        stem = f"batch-{i:04}"
        raw = b[stem + ".json"]
        assert sha256(raw).hexdigest() == b[stem + ".sha256"].decode().strip()
        batch = json.loads(raw)
        assert batch["identity"] == ident and batch["index"] == i
        for s in batch["samples"]:
            arm, file = s["arm"].split("@")[0], Path(s["file"]).stem
            assert s["termination"] == "success" and s["hash"] == HASHES[file]
            if s["threads"] == 10 and arm in ("stock-D", "stock-J"):
                key = (arm[-1], file, s["round"])
                assert key not in seen
                seen.add(key)
                yield (
                    *key,
                    s["wall"],
                    s["last_byte_s"],
                    s["cpu"],
                    s["rss_kb"],
                    s["wall"] - s["last_byte_s"],
                )
    assert len(seen) == 18 * rounds


def main():
    runs = [
        (
            "bench-streaming-8gbs-i9/20261231T115221Z-7cd5ba61c667-batch-0003",
            "5f3dbec898bda013a6b01d142e72068767509608a34627acae48cf277e1df561",
            4,
            128,
        ),
        (
            "bench-streaming-8gbs-v2-i9/20261231T215404Z-3f8d18710709-batch-0001",
            "9312b0cc325dce73b05fd462a02d421d2d936dc3bcf71c1cb9b1ae28e012f32e",
            2,
            60,
        ),
    ]
    with (DATA / "stock.tsv").open("w") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow("attempt layout corpus rounds wall_ms eof_ms cpu_ms rss_kib drop_ms".split())
        for i, run in enumerate(runs, 1):
            rows = defaultdict(list)
            for layout, file, _, *values in stock(*run):
                rows[layout, file].append(values)
            for key, group in sorted(rows.items()):
                assert len(group) == run[3]
                w.writerow(
                    [
                        i,
                        *key,
                        len(group),
                        *(
                            round(median(col) * scale, 6)
                            for col, scale in zip(zip(*group), (1000, 1000, 1000, 1, 1000))
                        ),
                    ]
                )
    b = bundle(
        "recalibrate-model/run-20261231T132505Z",
        "d7f3b30861674324aad33cb296d0c9eaf9eb32ca60f84f00d017f104c820b032",
    )
    c = json.loads(b["calibration.json"])
    assert c["commit"] == "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
    m = c["modes"]["stream"]
    assert m["threads"] == 10 and "x4" in m["file"]
    with (DATA / "roles.tsv").open("w") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(
            "round call wall scanner consumer other decoder1 decoder2 decoder3 decoder4 decoder5 decoder6".split()
        )
        for r in map(json.loads, gzip.decompress(b["samples.jsonl.gz"]).splitlines()):
            if (r["pass"], r["mode"], r["release"]) != ("clock", "stream", "v0.5.42"):
                continue
            assert not r["lost"]
            tids = defaultdict(Counter)
            for event, call, tid, stage, _, period in r["cells"]:
                assert event == "cpu-clock"
                tids[call, tid][stage] += period / 1e6
            for i, ms in enumerate(r["ms"]):
                roles = defaultdict(list)
                for (j, _), t in tids.items():
                    if i != j:
                        continue
                    if t["rank_front"] and t["spelling"]:
                        role = "decode"
                    elif t["huffman_scan"]:
                        role = "scan"
                    elif t["driver"]:
                        role = "read"
                    else:
                        assert set(t) <= {"libc", "other_overhead"}
                        role = "other"
                    roles[role].append(sum(t.values()))
                assert [len(roles[k]) for k in ("scan", "read", "other", "decode")] == [1, 1, 1, 6]
                w.writerow(
                    [
                        r["round"],
                        i,
                        ms,
                        *roles["scan"],
                        *roles["read"],
                        *roles["other"],
                        *sorted(roles["decode"]),
                    ]
                )
    (DATA / "lent.json").write_text(json.dumps(m, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
