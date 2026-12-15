"""Build isolated overlays from the unchanged src tree."""
from pathlib import Path
import subprocess as sp
import os
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "166c4f1e1c735cebbe06ef0ce539370d0cf0a82d"
EARN = "d896303846e3cad3d8af8f03af878770754d31c9"
PRIOR = "research/composition-probes/osf-page-settlement"
FLAGS = ["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "target-cpu=native", "-C", "codegen-units=1"]
FLAT = ['--cfg', 'feature="out-scratch-flat"']

def extract(dst, pin=BASE, full=False):
    files = ["src"]
    if full:
        files.extend(["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md",
                    "examples", "tests", "benches", "research/composition-probes/cycle-tape-emitter-i9/src"])
    dst.mkdir(parents=True)
    assert sp.check_output(["git","rev-parse",pin+":src"],cwd=ROOT,text=True).strip()=="9747fed2cff1fe6110ac5ec6b416f1c0be1de68d"
    sp.run(["tar","-xC",dst], check=True, input=sp.check_output(["git","archive",pin,*files],cwd=ROOT))

def prior(dst):
    def blob(f):
        return sp.check_output(["git","show",f"{EARN}:{PRIOR}/{f}"],cwd=ROOT)
    sp.run(["git","apply","-"],check=True,cwd=dst,input=blob("instrument.patch"),
           env={"PATH":os.environ["PATH"],"GIT_CEILING_DIRECTORIES":str(dst.parent)})
    for f,g in [("cursor.rs","page_cursor.rs"),("live.rs","open/page_speller.rs"),("tests.rs","page_cursor/tests.rs")]:
        (dst/"src"/g).parent.mkdir(exist_ok=True)
        (dst/"src"/g).write_bytes(blob(f))

def build(dst, arm):
    extract(dst)
    cfg = []
    if arm=="earn":
        prior(dst)
        cfg = ["--cfg","earned"]
    elif arm!="stock":
        from change import patch
        patch(dst/"src", arm)
    sp.run(FLAGS+FLAT+["--crate-type","rlib","--crate-name","mibz2","src/lib.rs"],cwd=dst,check=True)
    sp.run(FLAGS+cfg+[HERE/"borrowed.rs","--extern","mibz2=libmibz2.rlib","-o","read"],check=True,cwd=dst)

if __name__=="__main__":
    for a in sys.argv[2:]:
        build(Path(sys.argv[1]).resolve()/a, a)
