"""Verify archived identities, released patch and registered input digests."""
from pathlib import Path
from hashlib import sha256
import json,subprocess,sys
from grid import files
old=Path("../archive/run-20261227T192942Z")
assert sha256(Path("../receipt.tgz").read_bytes()).hexdigest()=="6c279b34109baf27422dc9a3bb369449cabfadba1ab838fc4f0a18b52b69486a"
assert old.joinpath("commit.txt").read_text().strip()=="58b4ce5b0990e3d17aed8c3bc81a726a1a11ec99"
assert old.joinpath("score.json").read_bytes()==subprocess.check_output([sys.executable,"../pin/score.py",old/"runs.jsonl"])
print("archived bundle and offline score identical")
for name,path in files.items():
    print(name,sha256(Path(path).read_bytes()).hexdigest())
for a in "base lazy frames demand pools private toggle".split():
    tree=Path("../vm-"+a)
    lines="".join(f"{sha256(p.read_bytes()).hexdigest()}  {p.relative_to(tree)}\n" for p in sorted(tree.joinpath("src").rglob("*"),key=str) if p.is_file())
    d=sha256(lines.encode()).hexdigest()
    print(a,d)
    if a in ("base","lazy","frames"): assert d in Path("../pin/run.sh").read_text()
    if a=="demand": assert d in Path("qualification.sh").read_text()
