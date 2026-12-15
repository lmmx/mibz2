"""Compare the exact previous patch and the changed address computation."""
from pathlib import Path
import hashlib
import subprocess as sp
import os, sys, random, shutil

here=Path(__file__).resolve().parent
d=Path(sys.argv[1]).resolve()
src="f2651ea66d45014476ac1e5f5ae7d8033314ce00"
repo=Path(sp.check_output(["git","rev-parse","--show-toplevel"],text=True).strip())
base="f6c71f8d17e2b7fbe02fc374eeb78326b32c07b6:research/foundations/checkpoint-20261215"
file="src/open/endpoint/out_scratch_flat.rs"
patch=sp.check_output(["git","show",base+"/results/fast.patch"])
assert hashlib.sha256(patch).hexdigest()=="0fcf674a48c1fbcf6fd8d7c1f004158829affd180d573fd9961f624b1efb8ebc"
arms=["stock","fast","a6","both"]
flags=["rustc","--edition","2021","-C","opt-level=3","-C","target-cpu=native","-C","codegen-units=1"]
def build(a):
    dest=d/"cross"/a
    dest.mkdir(parents=True,exist_ok=True)
    raw=sp.check_output(["git","-C",repo,"archive",src,"src"])
    sp.run(["tar","-xC",dest],input=raw,check=True)
    f=dest/file
    assert f.read_bytes()==(d/"owned"/file).read_bytes()
    if a=="fast":
        sp.run(["patch","--batch","--fuzz=0","-p1"],input=patch,cwd=dest,check=True)
    if a in ("a6","both"):
        shutil.copyfile(d/"w6"/file,f)
    if a=="both":
        add=(d/"cross/fast"/file).read_text()
        i=add.index("impl FlatSlice<'_> {\n    // Copy a short pair")
        helper=add[i:add.index("\n}",i)+2]
        s=f.read_text()
        assert s.count("let word = tape.put(wx, wy);")==1
        f.write_text(s.replace("let word = tape.put(wx, wy);","let word = tape.put_short(wx, wy);")+"\n"+helper+"\n")
    sp.run(flags+["--crate-name","mibz2","--crate-type","rlib","--cfg",'feature="out-scratch-flat"',"src/lib.rs"],check=True,cwd=dest)
    sp.run(flags+[here/"borrowed.rs","--extern","mibz2=libmibz2.rlib","-o","read"],check=True,cwd=dest)
if sys.argv[2]=="build":
    for a in sys.argv[3:] or arms:
        build(a)
else:
    _,_,_,w,ref=sys.argv
    for copies,rounds,seed in [(1,12,842236),(4,24,652543)]:
        rng=random.Random(seed)
        env=dict(os.environ)
        env.pop("GLIBC_TUNABLES",None)
        children={}
        try:
            with (d/f"borrow{copies}.log").open("x") as f:
                expected=None
                for a in arms:
                    child=sp.Popen(["taskset","-c","0-3",d/"cross"/a/"read",w,ref,str(copies)],env=env,
                                   stdin=sp.PIPE,stdout=sp.PIPE,text=True)
                    children[a]=child
                    row=child.stdout.readline().split()
                    assert len(row)==3 and row[0]=="ok" and (expected is None or row==expected)
                    expected=row
                for i in range(rounds+1):
                    order=arms[:]
                    rng.shuffle(order)
                    for a in order:
                        c=children[a]
                        print(a,file=c.stdin,flush=True)
                        row=c.stdout.readline().split()
                        assert len(row)==8 and row[0]==a and row[2:4]==expected[1:]
                        if i:print(*row,file=f,flush=True)
        finally:
            for c in children.values():
                c.stdin.close()
                assert c.wait()==0
