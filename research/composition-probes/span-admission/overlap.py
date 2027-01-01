"""Re-analyze the existing sweep only. Windows cover service, not table lifetime."""
import json
from pathlib import Path
import statistics as st

source = Path(__file__).parent / "vm/sweep.jsonl"
data = [json.loads(line) for line in source.read_text().splitlines()]
serial = {(x["sha"], x["r"], i): (b-a, bits, links, output)
          for x in data if x["width"] == 1
          for _, i, a, b, bits, links, output in x["blocks"]}
print("shape width median_same_job_vs_serial p90_ratio links_in_service_mean_MiB peak_MiB")
for name in dict.fromkeys(x["name"] for x in data):
    for w in [1, 2, 3, 4, 6, 9]:
        ratios, peaks, volumes = [], [], []
        for x in data:
            if (x["name"], x["width"]) != (name, w):
                continue
            edges = []
            for _, i, a, b, bits, links, output in x["blocks"]:
                dt, *shape = serial[x["sha"], x["r"], i]
                assert shape == [bits, links, output]
                ratios.append((b-a)/dt)
                size = links * 4 / (1 << 20)
                edges.extend([(a, size), (b, -size)])
            now = x["start"]
            outstanding = peak = integral = 0
            for t, change in sorted(edges):
                integral += (t-now)*outstanding
                outstanding += change
                peak = max(peak, outstanding)
                now = t
            assert outstanding == 0 and now <= x["stop"]
            peaks.append(peak)
            volumes.append(integral / (x["stop"]-x["start"]))
        assert len(peaks) == 2
        print(name, w, *(round(q, 4) for q in (st.median(ratios),
              st.quantiles(ratios, n=10, method="inclusive")[8], st.mean(volumes), max(peaks))))
