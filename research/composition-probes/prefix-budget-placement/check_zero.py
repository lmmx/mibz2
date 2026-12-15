"""Check the isolated allocation helper. Only disposable Miri builds execute mutants."""
import os, resource, shutil, subprocess as sp, sys
from pathlib import Path
here=Path(__file__).resolve().parent
d=Path(sys.argv[1]).resolve()
d.mkdir(parents=True)
for f in ["zero.rs","zero_check.rs"]:shutil.copyfile(here/f,d/f)
nightly="nightly-2026-12-15"
sysroot=sp.check_output(["cargo","+"+nightly,"miri","setup","--print-sysroot"],text=True).strip()
check=["rustup","run",nightly,"miri","--sysroot",sysroot,"--edition","2021","-Zmiri-strict-provenance","zero_check.rs"]
sp.run(["rustc","--edition","2021","-O","zero_check.rs"],cwd=d,check=True)
sp.run([d/"zero_check"],cwd=d,check=True)
def cap():
    resource.setrlimit(resource.RLIMIT_AS,(150<<20,150<<20))
    resource.setrlimit(resource.RLIMIT_CORE,(0,0))
sp.run([d/"zero_check","null"],preexec_fn=cap,cwd=d,check=True)
sp.run(check,cwd=d,check=True)
s=(here/"zero.rs").read_text()
for ident,old,new in [
    ("initialization", "unsafe { alloc_zeroed(layout) }","unsafe { std::alloc::alloc(layout) }"),
    ("length", "from_raw_parts(p, n, n)", "from_raw_parts(p, n - 1, n)"),
    ("capacity", "from_raw_parts(p, n, n)", "from_raw_parts(p, n, n + 1)"),
    ("empty", "if n == 0", "if n == 1"),
]:
    assert s.count(old)==1
    (d/"zero.rs").write_text(s.replace(old,new))
    r=sp.run(check,cwd=d,capture_output=True,text=True,timeout=90)
    msgs=[line for line in r.stderr.splitlines() if "Undefined Behavior" in line or "panicked at" in line or "assertion" in line or "uninitialized" in line]
    assert r.returncode!=0 and msgs,(ident,r.stderr[:600])
    print(ident,"mutation detected",msgs[0],flush=True)
(d/"zero.rs").write_text(s)
