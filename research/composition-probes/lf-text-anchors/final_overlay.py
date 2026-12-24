"""Use a second disposable export. The two controls have their own binary."""
from pathlib import Path
import subprocess as sp

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REV = "b48edda38aa1e0ad51d221862831153ac2708dcf"
WORK = ROOT/"target"/"jump-final"
WORK.mkdir(exist_ok=True, parents=True)
src = WORK/"src"
archive = sp.check_output(["git","archive",REV,"Cargo.toml","Cargo.lock","src","examples","benches","tests","README.md"],cwd=ROOT)
sp.run(["tar","xf","-"],cwd=WORK,input=archive,check=True)

def patch(path,old,new):
    f=src/path
    s=f.read_text()
    assert s.count(old)==1,(f,old)
    f.write_text(s.replace(old,new))

def rust(name):
    return (HERE/f"{name}.rs").read_text()

base=rust("frontier")
base=base[base.index("#[derive(Clone)]"):base.index("fn run<const")]
pre=rust("direct")
base+=pre[:pre.index("thread_local!")]
base+=rust("final_direct")
base+=pre[pre.index("/// Independent,"):]
(src/"jump.rs").write_text("#![forbid(unsafe_code)]\n"+base)
(src/"jump").mkdir(exist_ok=True)
(src/"jump"/"landing.rs").write_text(rust("landing"))
with (src/"lib.rs").open("a") as f:
    f.write("\n#[doc(hidden)] pub mod jump;\n")
driver=rust("driver").replace("matches!(mode, 1 | 2)","mode == 12")
driver=driver.replace("matches!(mode, 3 | 4 | 5)","matches!(mode, 10 | 11)")
driver=driver.replace("if mode == 5 { 7 } else { 8 }","9")
assert "select(9," in driver and "mode == 12" in driver
(src/"main.rs").write_text(driver)

place="placed/contiguous.rs"
patch(place,"struct Buffer {","struct Buffer {\n    anchored: Option<crate::jump::Pages>,")
patch(place,"        buf.settled_crc = None;","        buf.anchored = None;\n        buf.settled_crc = None;")
hook="            if n >= 65_536 {"
patch(place,hook,hook+"""
                let arm=crate::jump::mode();
                if arm!=0{
                    let pages=crate::jump::prepare(s.runs.records(),n,ptr,bit,arm)?;
                    let len=pages.bytes();
                    buf.anchored=Some(pages);
                    self.syms=b.syms;
                    return Some(Plan{end:br.bit_pos(),level,len,crc:b.crc});
                }""")
hook="    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {"
patch(place,hook,hook+"""
        if let Some(pages)=&self.anchored{
            return pages.finish(dst,k);
        }""")
sp.run(["cargo","build","--locked","--release","--bin","mibz2"],cwd=WORK,check=True)
