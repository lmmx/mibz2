"""Run from the repo root. Give the parent directory of build.sh's four destinations."""
import itertools
import json
import math
import os
import statistics as st
import subprocess
import sys
from pathlib import Path

from inputs import files, HASH


def run(home, output):
    paths = files(stream=True)
    sizes = {}
    with output.open("x") as f:
        def once(name, t, layout, role, r, phys, order):
            ab = home / f"{role}-{layout}/target/release/examples/ab"
            env = dict(os.environ)
            env.pop("VM_PHYS", None)
            if phys:
                env["VM_PHYS"] = str(phys)
            raw = subprocess.check_output(
                [ab, "child", "mibz2", str(t), paths[name]], env=env, timeout=180, text=True
            )
            row = json.loads(raw.splitlines()[-1])
            row.update(name=name, t=t, layout=layout, role=role, r=r, phys=phys, order=order)
            print(json.dumps(row), file=f, flush=True)
            assert not row["err"] and row["hash"] == HASH[name] and row["wall"] > 0, row
            assert row["out"] == sizes.setdefault(name, row["out"]) > 0

        # Native quota fallback and a forced ten-thread *oversubscription* check.
        for name, (t, phys), role in itertools.product(
            ("pattern-gen", "wikidata"), ((4, None), (10, 10)), ("stock", "cand")
        ):
            once(name, t, "D", role, -1, phys, 0)
        for layout, role in itertools.product("DJ", ("stock", "cand")):
            once("wikidata", 4, layout, role, -2, 4, 0)
        for r in range(12):
            for j, name in enumerate(paths):
                for t in ([4, 2] if r % 2 == 0 else [2, 4]):
                    for k, layout in enumerate("DJ" if (r+j) % 2 == 0 else "JD"):
                        order = ["stock", "cand"]
                        if (r+j+(layout == "J")) % 2:
                            order.reverse()
                        for idx, role in enumerate(order):
                            once(name, t, layout, role, r, 4, idx)


def ci(v):
    assert len(v) == 12
    m = st.mean(v)
    e = 2.200985 * st.stdev(v) / math.sqrt(12)
    return [round(math.exp(x), 4) for x in (m, m-e, m+e)]


def analyze(path):
    data = [json.loads(x) for x in path.read_text().splitlines()]
    assert len(data) == 876
    print("file t D J wall lo hi last_byte lo hi cpu rss_stock_MiB rss_cand_MiB max_stock max_cand")
    for name, t in itertools.product(HASH, [4, 2]):
        rows = {(x["r"], x["layout"], x["role"]): x for x in data
                if x["r"] >= 0 and x["name"] == name and x["t"] == t}
        assert len(rows) == 48
        def ratios(key, layouts="DJ"):
            return ci([st.mean(math.log(rows[r,l,"cand"][key] / rows[r,l,"stock"][key])
                               for l in layouts) for r in range(12)])
        rss = [round(op(x["rss_kb"]/1024 for (_,_,a),x in rows.items() if a == role), 2)
               for op in (st.median, max) for role in ("stock", "cand")]
        print(name,t,ratios("wall","D")[0],ratios("wall","J")[0],
              *ratios("wall"),*ratios("last_byte_s"),ratios("cpu")[0],*rss)


if __name__ == "__main__":
    if len(sys.argv) == 3:
        run(Path(sys.argv[1]), Path(sys.argv[2]))
    analyze(Path(sys.argv[-1]))
