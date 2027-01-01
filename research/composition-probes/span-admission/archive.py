"""Independent scaling context from the archived i9 0.5.42 competitor sweep."""
from pathlib import Path
import json
import statistics as s

base = Path(__file__).resolve().parents[3]
print("shape t n output_B GB/s ms cpu_ms occupancy peak_MiB")
for p in sorted((base / "bench/competitors").glob("*-stream-*0.5.42/runs.jsonl")):
    meta = json.loads(p.with_name("meta.json").read_text())
    assert meta["complete"] and meta["release"] == "0.5.42"
    data = [json.loads(x) for x in p.read_text().splitlines()]
    for name in meta["files"]:
        for t in range(1, 21):
            rows = [x for x in data if x["decoder"] == "mibz2" and x["corpus"] == name and x["threads"] == t]
            assert len(rows) == meta["rounds"]
            assert len(set((x["hash"], x["out"]) for x in rows)) == 1
            assert all(x["termination"] == "success" for x in rows)
            wall = s.median(x["wall"] for x in rows)
            cpu = s.median(x["cpu"] for x in rows)
            print(name,t,len(rows),rows[0]["out"],round(rows[0]["out"]/wall/1e9,3),
                  round(wall*1e3,3),round(cpu*1e3,3),round(cpu/wall,2),
                  round(max(x["rss_kb"] for x in rows)/1024,2))
