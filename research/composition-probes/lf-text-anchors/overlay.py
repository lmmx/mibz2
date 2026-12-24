"""Build a private copy of the direct route. No production files are edited."""
from pathlib import Path
import subprocess as sp

HERE=Path(__file__).resolve().parent
REPO=HERE.parents[2]
REV="b48edda38aa1e0ad51d221862831153ac2708dcf"
WORK=REPO/"target"/"jump-direct"
WORK.mkdir(exist_ok=True,parents=True)
src=WORK/"src"
archive=sp.check_output(["git","archive",REV,"Cargo.toml","Cargo.lock","src","examples","benches","tests","README.md"],cwd=REPO)
sp.run(["tar","xf","-"],cwd=WORK,input=archive,check=True)

def patch(path, old,new):
    f=src/path
    s=f.read_text()
    assert s.count(old)==1,(f,old)
    f.write_text(s.replace(old,new))

def append(path,s):
    with (src/path).open("a") as f:
        f.write("\n"+s+"\n")

base=(HERE/"frontier.rs").read_text()
base=base[base.index("#[derive(Clone)]"):base.index("fn run<const")]
(src/"jump.rs").write_text("#![forbid(unsafe_code)]\n"+base+(HERE/"direct.rs").read_text())
append("lib.rs","#[doc(hidden)] pub mod jump;")
(src/"main.rs").write_text((HERE/"driver.rs").read_text())
hook="            if n >= 65_536 {"
patch("placed/contiguous.rs",hook,hook+"""
                use crate::jump;
                let mode=jump::mode();
                if mode!=0 {
                    jump::KEY.set(bit % jump::period());
                    if matches!(mode,1|2|3|4|8) {
                        buf.pre=jump::expand(s.runs.records(),n,ptr,mode);
                        let len=rle::plan(&buf.pre,&mut buf.runs,k).ok()?;
                        self.syms=b.syms;
                        return Some(Plan{end:br.bit_pos(),level,len,crc:b.crc});
                    }
                }
""")
prog="open/out_tail_tour/program.rs"
patch(prog,"pub(crate) struct Program {","""pub(crate) struct Program {
    sampled: Option<std::sync::Arc<Vec<(u32,u32)>>>,
    links: Vec<u32>,
    bits: u32,
    count: usize,
""")
hook="        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;"
patch(prog,hook,"""
        self.sampled=None;
        if crate::jump::mode()==7 {
            self.supply(o,m,root,bits,end)?;
        }
        if crate::jump::mode()==5 {
            let entries=crate::jump::POSITIONS.lock().unwrap().get(&crate::jump::KEY.get()).cloned()?;
            self.sampled=Some(entries);
            self.bits=bits;
            self.count=m;
            std::mem::swap(&mut self.links,&mut o.edges);
            crate::jump::hit();
        }else{
"""+hook+"\n        }")
hook="        self.emit(scratch, dst, kernels)"
patch(prog,hook,"""        if let Some(samples)=&self.sampled {
            return self.independent(samples,dst,kernels);
        }
"""+hook)
append(prog,(HERE/"pages.rs").read_text())
sp.run(["cargo","build","--locked","--release","--bin","mibz2"],cwd=WORK,check=True)
