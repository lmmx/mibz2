"""Install a single, checked variant in a private copy of the actual decoder."""
from pathlib import Path
import shutil
import subprocess as sp
import sys

here = Path(__file__).resolve().parent
dest = Path(sys.argv[1]).resolve()
options = sys.argv[2:]
sys.path.insert(0,str(dest.parent/"hole"))
import overlay as gap

src = dest / "src"
shutil.copytree(dest.parent/"owned/src", src, dirs_exist_ok=True)
f = src/"open/endpoint/out_scratch_flat.rs"
code = f.read_text()
once = gap.once
phase = "phase" in options
if phase or "hole" in options:
    code = gap.insert_gap(code)
call = gap.GAP
if "hole" not in options:
    header = "    fn induced_out_scratch_flat_with<L: Links>"
    l = code.index(header)
    r = code.index("\n    }", l) + len("\n    }")
    m = code[l:r]
    i = m.index("        let mut e = FlatSliceElim::<L>")
    k = m.index("        // " + chr(96) + "hdr" + chr(96), i)
    body = """
        let (raw, rest)=arena.split_at_mut(4*most);
        let (a,_)=raw.as_chunks_mut::<4>();
        let (b,ids)=rest.split_at_mut(most);
        let (x,j,t)=form_pop(strips_raw,image_order,n,a,b,ids)?;
        stats.open_nodes=t;
        stats.spirals=false;
        let mut tape=tape;
        let x=reduce_pop(a,b,x,j,n,&mut tape,&mut stats.steps)?;
        let head=release_pop(a,x);
        let live_nodes_words=4*most;
"""
    m = once(m[:i]+body+m[k:],header,"    fn induced_pop").replace("L::","Narrow::")
    m = once(m, "let mut id = Narrow::next(live, 0, 0);", "let mut id = head;")
    helper = (here/"pop.rs").read_text()
    import modifications as mods
    if "forward" in options:
        helper,m=mods.forward(helper,m,once)
    if "fixed" in options:
        assert "forward" in options
        helper=helper[:helper.index("fn form_pop(")]+(here/"fixed.rs").read_text()+helper[helper.index("fn reduce_pop("):]
        m=once(m,"let head=1u32;", "let head=(2*ns+2) as u32;")
    if "tails" in options:
        assert "fixed" in options
        helper=(here/"tails.rs").read_text()
        m=once(m,"let (b,ids)=rest.split_at_mut(most);","let _=rest;")
        m=once(m,"image_order,n,a,b,ids","image_order,n,a")
        m=once(m,"reduce_pop(a,b,x,j","reduce_pop(a,x,j")
    if "linear" in options:
        assert "tails" in options
        helper=helper[:helper.index("fn form_pop(")]+(here/"linear.rs").read_text()+helper[helper.index("#[inline(always)]"):]
    if "bridge" in options:
        assert "tails" in options
        if "linear" in options:
            helper=once(helper,"let mut x = 0;", "let mut x = 0; a[0]=[if raw.first()==Some(&0){2<<16}else{1<<16},0,0,0];")
        helper,m=mods.bridge(helper,m,once)
    if "conditional" in options:
        assert "bridge" in options
        helper=mods.conditional(helper,once)
    code = code[:r]+"\n\n"+m+code[r:]+"\n"+helper
    call = "self.induced_pop(ns, n, thin, stats, most, scratch_out)"
if phase:
    call = "self.measure_pop(ns, n, thin, stats, most, scratch_out)"
code = once(code, gap.STOCK, call)
if phase:
    code += "\n"+(here/"phase.rs").read_text()
    with (src/"lib.rs").open("a") as tmp:
        tmp.write("""
fn main(){
    let v=std::env::args().collect::<Vec<_>>();
    let src=std::fs::read(&v[1]).unwrap();
    let raw=std::fs::read(&v[2]).unwrap();
    assert!(decode(&src).unwrap()==raw);
}
""")
if "detail" in options:
    from detail import detail
    code=detail(code,once)
assert code.count("unsafe {") == f.read_text().count("unsafe {")
f.write_text(code)
flags = ["rustc","--edition","2021","-C","opt-level=3","-C","target-cpu=native",
         "-C","codegen-units=1","--cfg",'feature="out-scratch-flat"',"--crate-name","mibz2"]
flags += ["-o","probe"] if phase else ["--crate-type","rlib"]
sp.run(flags+["src/lib.rs"],cwd=dest,check=True)
