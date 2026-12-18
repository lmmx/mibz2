"""Single isolated decoder build. The baseline src, linear and #3430 are pinned."""
import os, subprocess as sp, sys
from pathlib import Path

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]
BASE="adbfb8d9dcaad2b020b4405e6fc04b382bb6be94"
CURRENT="15b5aaa03f39918cf88b4a2cc1d1e7ae68d8ca7b"
VECTOR="a5ae4b37e3a961a3e2a38b159eeaed4508ca7640"
LINEAR="39bc105bb927e1b77f5f3afe54dcfa71df0b08bb"
OPT=["rustc","--edition","2021","-C","target-cpu=native","-C","opt-level=3","-C","codegen-units=1"]
FEATURES=["--cfg",'feature="out-scratch-flat"',"--cfg",'feature="pooled-division"']

def git(*args):
    return sp.check_output(["git",*args],cwd=ROOT)

def stage(d, full=False, current=False):
    d.mkdir(parents=True)
    src=d/"src"
    files=["src"]
    if full:
        files+=["Cargo.toml","Cargo.lock","rust-toolchain.toml","README.md","tests","examples","benches",
                "research/composition-probes/cycle-tape-emitter-i9/src"]
    assert git("rev-parse",BASE+":src").decode().strip()=="9747fed2cff1fe6110ac5ec6b416f1c0be1de68d"
    assert git("rev-parse",CURRENT+":src").decode().strip()=="cc0a5166d95e35bfe32f4796361e71a1a8c2c2f5"
    sp.run(["tar","-xC",d],check=True,input=git("archive",CURRENT if current else BASE,*files))
    for pin in (LINEAR,VECTOR):
        names=git("diff","--name-only",BASE,pin,"--","src").decode().splitlines()
        assert names==["src/placed.rs","src/placed/contiguous.rs"],names
    (src/"placed").mkdir(exist_ok=True)
    (src/"placed/contiguous.rs").write_bytes(git("show",LINEAR+":src/placed/contiguous.rs"))
    (src/"placed/vector.rs").write_bytes(git("show",VECTOR+":src/placed/contiguous.rs"))
    with (src/"placed/contiguous.rs").open("a") as f:
        f.write("\npub mod budget;\n")
    (src/"placed/contiguous").mkdir()
    (src/"placed/contiguous/budget.rs").write_bytes((HERE/"budget.rs").read_bytes())
    placed = src/"placed.rs"
    source = placed.read_text()
    for test in ("bzip2", "text"):
        needle = f"    fn {test}("
        assert source.count(needle)==1
        source = source.replace(needle, f"    pub(super) fn {test}(")
    placed.write_text(source)
    with (src/"placed.rs").open("a") as f:
        f.write("\npub mod contiguous;\npub mod vector;\n")
    with (src/"lib.rs").open("a") as f:
        f.write('\n#[cfg(feature="pooled-division")]\nmod demand_zero;\n')
    (src/"demand_zero.rs").write_bytes((HERE/"zero.rs").read_bytes())

def lib(d):
    sp.run(OPT+FEATURES+["--crate-type","rlib","--crate-name","mibz2","src/lib.rs"],cwd=d,check=True)

def driver(d,driver):
    sp.run(OPT+[HERE/(driver+".rs"),"--extern","mibz2=libmibz2.rlib","-o",driver],cwd=d,check=True)

if __name__=="__main__":
    d=Path(sys.argv[1]).resolve()
    if "stage" in sys.argv:stage(d,"full" in sys.argv,"current" in sys.argv)
    if "lib" in sys.argv:lib(d)
    for entry in sys.argv[2:]:
        if entry not in ("stage","full","lib","current"):driver(d,entry)
