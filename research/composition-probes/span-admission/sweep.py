"""One output handoff per decoded block. No input lookup or scheduling in the library."""
import bz2
import hashlib
import json
import statistics as st
import subprocess
import sys
from pathlib import Path

from inputs import files


def sweep(home, raw):
    src = files()
    # One exact multistream boundary, after the first full Wikidata window.
    wiki = src["wikidata"].read_bytes()
    part = wiki[:wiki.index(b"BZh91AY&SY", 10)]
    assert len(bz2.decompress(part)) == 19800013
    small = bz2.compress(b"ABCde" * 460000, compresslevel=1)
    mix = small + part + small
    for name, blob in [("first",part),("period5",small),("mixed",mix)]:
        src[name] = home / f"{name}.bz2"
        src[name].write_bytes(blob)
    # Replicate short files inside the same kernel loop to expose steady occupancy.
    shapes = {"period5":2,"pattern":6,"pattern-gen":1,"mixed":1,"first":1,
              "text":1,"records":5,"random":5,"runs":12,"onebyte":6}
    widths = [1, 4, 2, 9, 3, 6]
    with raw.open("x") as f:
        for r in range(2):
            for name, repeat in shapes.items():
                path = src[name]
                sha = hashlib.sha256(path.read_bytes()).hexdigest()
                for w in (widths if r == 0 else widths[::-1]):
                    cmd = [home/"target/release/examples/span_probe",str(w),path,str(repeat)]
                    out = subprocess.check_output(cmd, text=True, timeout=180)
                    header, *blocks = [list(map(int,line.split())) for line in out.splitlines()]
                    a,b,private,free,syms,queues = header
                    assert sorted(x[1] for x in blocks) == list(range(len(blocks)))
                    assert all(a <= x[2] < x[3] <= b and len(x)==7 for x in blocks)
                    print(json.dumps(dict(name=name,sha=sha,r=r,width=w,repeat=repeat,
                        start=a,stop=b,private=private,free=free,syms=syms,queues=queues,
                        blocks=blocks),separators=(",",":")),file=f,flush=True)


def summarize(path):
    data = [json.loads(x) for x in path.read_text().splitlines()]
    assert len(data)==120
    print("shape width blocks active GB/s mean_ms p90_ms private_MiB shelf_MiB free_MiB link_MB logical_MB logical_GB/s")
    for name in dict.fromkeys(x["name"] for x in data):
        totals = set()
        for w in [1,2,3,4,6,9]:
            results = []
            for x in data:
                if (x["name"],x["width"]) != (name,w):
                    continue
                dur = (x["stop"]-x["start"])/1e9
                blocks = x["blocks"]
                size = sum(b[6] for b in blocks)
                links = sum(b[5] for b in blocks)
                totals.add((len(blocks),size,links))
                # One u32 store + one read per fallback row, and output write,
                # consumer read and copy destination write for every byte.
                traffic = links*8 + size*3
                spans = [(b[3]-b[2])/1e6 for b in blocks]
                results.append([len(blocks), sum(spans)/1000/dur, size/1e9/dur,
                    st.mean(spans), st.quantiles(spans,n=10,method="inclusive")[8],
                    x["private"]/2**20, (x["syms"]+x["queues"])/2**20,
                    x["free"]/2**20, links*8/1e6, traffic/1e6, traffic/1e9/dur])
            assert len(results)==2
            print(name,w,*(round(st.mean(z),3) for z in zip(*results)))
        assert len(totals)==1


if __name__ == "__main__":
    if len(sys.argv)==3:
        sweep(Path(sys.argv[1]),Path(sys.argv[2]))
    summarize(Path(sys.argv[-1]))
