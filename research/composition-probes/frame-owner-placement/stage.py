"""Same binary, including both direct-placement controls and the current default."""
from pathlib import Path
import subprocess as sp
import sys, importlib.util

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "1df9863288bed6150c7574ddf6ed317ffeda4a0d"
PRIOR = "67301659ea3f2f39b25122a3136ba24f2d9f2e5e"
SUB = "research/composition-probes/prefix-budget-placement"
WIRE = '''        "frame" => contiguous::frame::decode(input, w, w),
'''
def git(*args):
    return sp.check_output(["git", *args], cwd=ROOT)

def inherited(f):
    return git("show", PRIOR+":"+SUB+"/"+f)

def stage(d, mode):
    d.mkdir(parents=True)
    for f in ("drive.rs", "stage.py", "budget.rs", "zero.rs", "bench.py", "score.py"):
        (d/f).write_bytes(inherited(f))
    spec=importlib.util.spec_from_file_location("previous", d/"stage.py")
    base=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(base)
    base.ROOT=ROOT
    assert git("rev-parse", BASE+":src") == git("rev-parse", base.CURRENT+":src")
    work=d/"build"
    base.stage(work, True, True)
    mod=work/"src/placed/contiguous"
    with mod.with_suffix(".rs").open("a") as f:
        f.write("\npub mod frame;\n")
    (mod/"frame.rs").write_bytes((HERE/"frame.rs").read_bytes())
    p=d/"drive.rs"
    s=p.read_text()
    anchor='        "budget" | "placed"'
    assert s.count(anchor)==1
    wire = WIRE
    if mode in ("slice", "counts"):
        from slice import methods, writer
        methods(work/"src")
        writer(work/"src")
        wire += '        "slice" => contiguous::slice::decode(input, w, w),\n'
        if mode=="counts":
            base.FEATURES.extend(["--cfg","probe_counts"])
    p.write_text(s.replace(anchor,wire+anchor))
    if mode=="quick":
        base.OPT[base.OPT.index("opt-level=3")]="opt-level=1"
    base.lib(work)
    base.driver(work,"drive")

if __name__=="__main__":
    stage(Path(sys.argv[1]).resolve(),sys.argv[2] if len(sys.argv)>2 else "release")
