"""Recover exact bench-data streams independently. Bzip2 integrity and sample indices checked before measurement."""
from pathlib import Path
import bz2, hashlib, json, subprocess, sys
ROOT = Path(__file__).resolve().parents[3]
CFE = Path(__file__).resolve().parent.parent / "compressed-front-end"
sys.dont_write_bytecode = True
sys.path.insert(0, str(CFE / "fused/i9"))
import arms

def bits(x, n):
    return f"{x:0{n}b}"

def stream(w):
    raw = (ROOT / spec["windows_dir"] / (w["name"]+".bin")).read_bytes()
    assert arms.sha256(raw) == w["sha256"]
    d = bits(int.from_bytes(raw, 'big'), len(raw)*8)
    magic, end = bits(0x314159265359, 48), bits(0x177245385090, 48)
    p = d.index(magic)
    chunks = []
    crc = 0
    while p >= 0:
        q = min((i for i in (d.find(magic,p+48), d.find(end,p+48)) if i >= 0), default=-1)
        if q < 0:
            break
        chunks.append(d[p:q])
        crc = ((crc << 1) & 0xffffffff) ^ (crc >> 31) ^ int(d[p+48:p+80],2)
        p = d.find(magic,q)
    assert len(chunks) == w["blocks"]
    s = "".join(chunks) + end + bits(crc,32)
    s += "0" * (-len(s)%8)
    return b"BZh9" + int(s,2).to_bytes(len(s)//8, "big")

spec = json.loads((ROOT / "bench/wikidata.json").read_text())
lists = Path(sys.argv[1])
lists.mkdir(parents=True,exist_ok=True)
for name, data, file, want in [
    ("wikidata", b"".join(map(stream,spec["windows"])), "corpora/wikidata.bz2", arms.WIKIDATA),
    ("h06", arms.window(), "target/cfe-join/in/h06.bz2", arms.H06)]:
    assert arms.sha256(data) == want
    path = ROOT / file
    path.parent.mkdir(parents=True,exist_ok=True)
    assert not path.exists() or path.read_bytes() == data
    path.write_bytes(data)
    decoded = bz2.decompress(data)
    assert subprocess.check_output(["bzip2","-dc",path]) == decoded
    print(name, len(data), want, len(decoded), arms.sha256(decoded), flush=True)
    census = subprocess.check_output([CFE/"cfe/target/release/blocks",path])
    (lists / (name+".blocks")).write_bytes(census)
    rows = [list(map(int,line.split())) for line in census.splitlines()]
    assert sum(r[5] for r in rows) > 0
    (lists / (name+".bits")).write_text("".join(f"{r[2]}\n" for r in rows))
    print(len(rows), "blocks,", sum(r[5]>=65536 for r in rows), "full")
    plan = subprocess.check_output([sys.executable,CFE/"join/meter/plan.py",name,lists,"model"])
    (lists / (name+".plan")).write_bytes(plan)
