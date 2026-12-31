"""Equal-share and shared-cache sensitivity. Preserve demand counts by stage."""
from pathlib import Path
import csv
import re
import subprocess
import sys
from collections import Counter, defaultdict

from receipts import table


def read(bin_name, paths, flags):
    cmd = [bin_name, "cache", "--machine", "i9", "--cores", str(len(paths)), *flags, *paths]
    output = subprocess.check_output(cmd, text=True).splitlines()
    info = output[0]
    fills, writebacks = map(int, re.search(r"fills (\d+) lines .* writebacks (\d+) lines", info).groups())
    stages = defaultdict(Counter)
    for r in csv.DictReader(output[1:], delimiter="\t"):
        if r["log"].isdigit():
            stages[r["stage"]].update({k: int(v) for k, v in r.items() if k not in ("stage", "log")})
    assert stages["ALL"]["DRAM"] == fills or "--prefetch" in flags
    return (fills, writebacks), stages


def main(w):
    proj = w / "proj/release/projectors"
    rows, totals = [], []
    keys = "line_acc L1 L2 L3 DRAM load_lines load_L1miss load_L2miss load_L3miss loads stores"
    for kind in ([sys.argv[2]] if len(sys.argv)>2 else ["stock", "q", "text", "text10"]):
        name = "text" if kind == "text10" else kind
        n = 8 if kind == "text" else 10
        traces = [w / "dstl" / (name + str(i % (8 if name == "text" else 10))) for i in range(n)]
        for option, flags in [
            ("cold", []),
            ("shared", ["--passes", "2"]),
            ("equal", ["--passes", "2", "--partition-l3"]),
            ("stagger", ["--passes", "2", "--stagger"]),
            ("stream", ["--passes", "2", "--prefetch", "stream"]),
        ]:
            counts, data = read(proj, traces, flags)
            totals.append([kind, n, option, *counts])
            for stage, values in data.items():
                rows.append([kind, n, option, stage, *(values[k] for k in keys.split())])
    prefix = sys.argv[2]+"-" if len(sys.argv)>2 else ""
    table(prefix+"cache.tsv", "case cores mapping stage " + keys, rows)
    table(prefix+"transfers.tsv", "case cores mapping fills writebacks", totals)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
