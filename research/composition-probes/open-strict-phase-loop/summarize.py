"""Read deterministic work totals and apply the frozen local screen."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
traffic = json.loads((HERE / "results/traffic-summary.json").read_text())
base = traffic["base"]["totals"]
result = {}
for arm, data in traffic.items():
    totals = data["totals"]
    result[arm] = {
        "Ir": totals[0],
        "Dr": totals[1],
        "Dw": totals[2],
        "change_percent_vs_base": [100 * (totals[i] / base[i] - 1) for i in range(3)],
        "explicit_rsp_reads": data["explicit_rsp_events"][1],
        "explicit_rsp_writes": data["explicit_rsp_events"][2],
        "screen": "CONTROL"
        if arm == "base"
        else ("PASS" if totals[0] < base[0] and totals[2] <= base[2] else "STOP"),
    }
minimal = traffic["minimal"]["totals"]
hoisted = traffic["hoisted"]["totals"]
result["hoist_increment"] = {
    "delta": [hoisted[i] - minimal[i] for i in range(3)],
    "percent": [100 * (hoisted[i] / minimal[i] - 1) for i in range(3)],
    "explicit_rsp_delta": [
        traffic["hoisted"]["explicit_rsp_events"][i] - traffic["minimal"]["explicit_rsp_events"][i]
        for i in (1, 2)
    ],
}
(HERE / "results/summary.json").write_text(json.dumps(result, indent=2) + "\n")
print(json.dumps(result, indent=2))
