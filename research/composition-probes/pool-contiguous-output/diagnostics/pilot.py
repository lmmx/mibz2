from pathlib import Path
from statistics import median
import json, subprocess, sys
sys.path.insert(0, "research/composition-probes/pool-contiguous-output")
from score import REF, CAND, check_sample, OUTPUT
files = ("corpora/wikidata.bz2", "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2")
records = []
with Path("target/placed-local-pilot.jsonl").open("x") as f:
    for i, order in enumerate([(REF,CAND),(CAND,REF),(CAND,REF),(REF,CAND)]):
        for path in files:
            for arm in order:
                name = Path(path).stem
                out = subprocess.check_output(["target/release/examples/ab", "child", arm, "4", path], text=True)
                row = json.loads(out)
                assert not row["err"], row["err"]
                row.update(corpus=name, arm=arm, round=i, termination="success", threads=4)
                check_sample(row, name)
                assert row["out"] == OUTPUT[name][0]
                f.write(json.dumps(row) + "\n")
                f.flush()
                records.append(row)
for path in files:
    name = Path(path).stem
    for arm in (REF,CAND):
        rows = [r for r in records if r["corpus"] == name and r["arm"] == arm]
        print(name,arm,"pairs",len(rows), "medians", {k:median(r[k] for r in rows) for k in ("api_s","wall","cpu","rss_kb")})
