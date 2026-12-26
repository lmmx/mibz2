"""Run the research-only internal tests in an independent source tree."""
import argparse
import os
from pathlib import Path
import subprocess as sp
from build import JCC, append, export, change

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("work",type=Path)
p.add_argument("arm")
p.add_argument("layout",choices=["D","J"])
a=p.parse_args()
name=f"{a.arm}-prop-{a.layout}"
src=a.work.resolve()/"src"/name
export(src, "whole", "s10" if a.arm=="s10h" else a.arm)
if a.arm == "w1":
    append(src, "src/open/interval_rle.rs", "w1_tests.rs")
    section="ordered_query_tests"
elif a.arm in ("v91","v92"):
    import early_shadow
    early_shadow.install(src,change,append,a.arm,test=True)
    section="rank_prefix_tests"
elif a.arm in ("h81","k84"):
    import guides_shadow
    guides_shadow.install(src,change,append,a.arm,test=True)
    section="rank_prefix_tests"
elif a.arm in ("c71","x72"):
    import gaps_shadow
    gaps_shadow.install(src,change,append,a.arm,test=True)
    section="rank_prefix_tests"
elif a.arm in ("f01","f03"):
    import positions_shadow
    positions_shadow.properties(src,change,append,a.arm)
    section="rank_prefix_tests"
elif a.arm in ("d04","d02"):
    import terminal_shadow
    from build import OSF,HERE
    terminal_shadow.install(src,change,append,test=True)
    file=src/"src/open.rs"
    body=file.read_text().rstrip()
    assert body.endswith("}")
    file.write_text(body[:-1]+(HERE/"terminal_columns.rs").read_text()+"}\n")
    checks=(HERE/"terminal_checks.rs").read_text().replace("RECORD","4" if a.arm=="d04" else "8")
    with (src/(OSF[:-3]+"/terminal.rs")).open("a") as f:
        f.write("\n"+checks)
    section="rank_prefix_tests"
elif a.arm in ("l14","l17"):
    import one_pass
    one_pass.tests(src,change,append)
    section="rank_prefix_tests"
elif a.arm in ("s10","s10h"):
    import seal_shadow
    from build import OSF
    seal_shadow.inject(src,change,append,test=True)
    if a.arm=="s10h":
        seal_shadow.lengths(src,change)
    append(src,"src/open.rs","rank_tests.rs")
    append(src,OSF,"s10_tests.rs")
    section="rank_prefix_tests"
elif a.arm in ("q3","b4"):
    import rank_shadow
    rank_shadow.inject(src,change,a.arm,test=True)
    append(src,"src/open.rs","rank_tests.rs")
    section="rank_prefix_tests"
elif a.arm == "e7":
    import e7
    e7.cover(src,change,append)
    section="dual_arrival_tests"
elif a.arm == "z3":
    import z3
    z3.cover(src)
    section="provisional_tests"
elif a.arm == "h10":
    import h10
    h10.cover(src,change,append)
    section="exact_hint_tests"
else:
    raise ValueError(a.arm)
env = os.environ.copy()
for key in ("RUSTFLAGS","CARGO_ENCODED_RUSTFLAGS","CARGO_BUILD_TARGET_DIR"):
    env.pop(key,None)
if a.layout=="J":
    env["RUSTFLAGS"]=JCC
target=a.work.resolve()/"build"/name
sp.run(["cargo","test","--locked","--release","--lib","--target-dir",target,
        section,"--","--nocapture"],cwd=src,env=env,check=True)
