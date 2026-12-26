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
