"""Compile the exact release's own components with a local driver as the sole main."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

P = Path(__file__).resolve().parent
S = Path(os.environ["S"])
BASE = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
arm, layout, driver = sys.argv[1:]
out = S/(arm+"-"+layout)
out.mkdir(exist_ok=True)
archive = subprocess.Popen(["git","archive",BASE,"src","rust-toolchain.toml"], stdout=subprocess.PIPE)
with tarfile.open(mode="r|",fileobj=archive.stdout) as tar:
    tar.extractall(out,filter="data")
assert archive.wait()==0
for name in ("specimen",driver):
    shutil.copyfile(P/(name+".rs"),out/"src"/(name+".rs"))
with (out/"src/open.rs").open("a") as f:
    f.write((P/"tour-wrapper.rs").read_text())
if driver=="narrow":
    for piece in ("raw","timed"):
        shutil.copyfile(P/(piece+".rs"),out/"src/open/out_tail_tour"/(piece+".rs"))
    if arm=="E4":
        subprocess.run(["git","apply","--whitespace=error",str(P/"arms/E4.patch")],cwd=out,check=True)
    with (out/"src/open/out_tail_tour.rs").open("a") as f:
        f.write("\nmod raw;\npub(crate) mod timed;\n")
if driver=="spell":
    shutil.copyfile(P/"grouped.rs",out/"src/open/out_tail_tour/grouped.rs")
    with (out/"src/open/out_tail_tour.rs").open("a") as f:
        f.write("\npub(crate) mod grouped;\n")
with (out/"src/lib.rs").open("a") as f:
    f.write("\nmod specimen;\nmod "+driver+";\nfn main() { "+driver+"::run(); }\n")
config = json.loads((P/"evidence/base-code.json").read_text())[layout]
args = ["rustc", "--crate-type=bin", "--edition=2021", "-C", "opt-level=3",
        "-C", "lto=fat", "-C", "codegen-units=1","-C","debuginfo=line-tables-only",
        "-A","dead_code", *config["rustflags"]]
if driver=="spell":
    assert {"avx2","bmi1"} <= set(Path("/proc/cpuinfo").read_text().split())
    args.extend(["-C","target-feature=+avx2,+bmi1"])
for feat in config["features"]:
    args.extend(["--cfg",'feature="'+feat+'"'])
args.extend(["--crate-name","mibz2","src/lib.rs","-o","clock"])
subprocess.run(args,cwd=out,env=dict(os.environ,CARGO_MANIFEST_DIR=str(out)),check=True)
with (out/"dis").open("w") as dis:
    subprocess.run(["objdump","-dC","-Mintel","clock"],cwd=out,stdout=dis,check=True)
