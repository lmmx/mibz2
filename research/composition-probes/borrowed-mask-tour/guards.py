"""Use sentinel-tour-paid fixtures and compare complete per-route outcomes."""
import bz2
import hashlib
import random
import struct
import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
target = here.parents[2] / "target/borrowed-mask-tour"
template = (here.parent / "sentinel-tour-paid/guards.py").read_text()
# Keep the original truncation positions and bit-flip seed.
ns = {"bz2":bz2,"Path":Path,"random":random,"sys":sys}
code = template[template.index("r = random.Random"):template.index("fixtures =")].replace("Path(sys.argv[1])","data_path")
ns["data_path"] = target / "train.bz2"
exec(code,ns)
valid, broken = ns["valid"], ns["broken"]
r = random.Random(3847)
for length in [15,16,17,31,32,33,254,255,256,1023]:
    raw = b"".join(r.randbytes(4) + bytes(range(65,65+length%50)) + b"0"*(length//2) for _ in range(2000))
    valid.append(bz2.compress(raw))
fixtures = b"".join(struct.pack("<I",len(x))+x for x in valid+broken)
print(len(valid),len(broken),hashlib.sha256(fixtures).hexdigest(),flush=True)
for arm in ["stock",*sys.argv[1:]]:
    folder = target/arm
    subprocess.run(["rustc","--edition=2021","-O","--extern",f"mibz2={folder}/libmibz2_{arm}.rlib",here/"guard.rs","-o",folder/"guard"],check=True)
    proc = subprocess.Popen([folder/"guard"], stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    from threading import Thread
    def write():
        proc.stdin.write(fixtures)
        proc.stdin.close()
    t = Thread(target=write)
    t.start()
    digest = hashlib.sha256()
    errors = 0
    for index,b in enumerate(valid+broken):
        raw = bz2.decompress(b) if index<len(valid) else None
        for route in range(5):
            h = proc.stdout.read(5)
            flag,size = struct.unpack("<cI",h)
            data = proc.stdout.read(size)
            assert len(data)==size
            if raw is not None:
                assert flag==b"O" and raw==data, (index,route)
            errors += flag==b"E"
            digest.update(h)
            digest.update(data)
    t.join()
    assert not proc.stdout.read() and proc.wait()==0
    print(arm,errors,digest.hexdigest(),flush=True)
    if arm=="stock":
        expected = digest.digest()
    assert expected==digest.digest()
