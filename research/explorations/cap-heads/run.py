"""Reuse the shared Rust scanner and counted reference. Compile in target only."""
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "research/cost-map"))
import census_corpora as shared  # noqa: E402

work = ROOT / "target/cap-heads"
work.mkdir(exist_ok=True)
for name in ("Cargo.toml", "Cargo.lock", "README.md"):
    shutil.copy2(ROOT / name, work / name)
for folder in ("src", "benches", "examples", "tests"):
    shutil.copytree(ROOT / folder, work / folder, dirs_exist_ok=True)
src = work / "src"
opened = src / "open.rs"
opened.write_text(opened.read_text().replace("fn within_cap(", "pub(crate) fn within_cap("))
with (src / "lib.rs").open("a") as f:
    f.write("\n#[doc(hidden)] pub mod heads;\n")
template = shared.CENSUS_MOD_RS


def part(start, end):
    return template[template.index(start):template.index(end, template.index(start))]


reader = part("    let k = Kernels::detect();", "        let huff_syms =")
reader = reader.replace(part("    let mut rows = Vec::new();", "    let mut blk_idx"), "")
reader = reader.replace(part("    let mut sf_scratch", "    loop {"), "")
column = part("            let mut syms_u16", "            n = ll.len();")
(src / "heads.rs").write_text(
    (HERE / "heads.rs").read_text()
    + part("fn within_cap_counted(", "fn count_rle1(")
    + "pub fn census(corpus_name: &str, data: &[u8]) {\n"
    + reader
    + """
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let h = b.syms.bytes.len() + 1;
        if !runs::takes_runs_compact(&b) {
    """
    + column
    + r"""
            println!("{corpus_name}\t{blk_idx}\tcolumn\t{}\t{h}\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0",ll.len());
        } else {
            let n = runs::front_compact(&b, &mut r_scratch, k).unwrap();
            let rs = r_scratch.records();
            let r = rs.len();
            let p = b.orig_ptr;
            let trusted = r_scratch.is_injective();
            let (a, ones) = marked(rs, p);
            let c = local(rs, true);
            if trusted {
                assert!(a.m >= c.m && a.m <= c.m+1 && a.s >= c.s && a.s <= c.s+1);
            }
            let (route, scanned, lazy, fa, fb) = match open::OpenCells::cap(r,n,p) {
                None => ("outside",0,0,false,false),
                Some(cap) if cap.m == u32::MAX => ("open_out",0,0,false,false),
                Some(cap) => {
                    let (ok,fa,fb,scan) = check(rs,p,cap,trusted);
                    assert_eq!(ok,a.m <= cap.m && a.s <= cap.strips);
                    let lazy = cells::lazy_counts_admit(r,n);
                    let route = match (lazy,ok) {
                        (true,true) => "open_lazy",
                        (true,false) => "reject_lazy",
                        (false,true) => "open_scan",
                        (false,false) => "reject_scan",
                    };
                    (route, if lazy {0} else {scan}, if lazy {scan} else {0},fa,fb)
                }
            };
            println!("{corpus_name}\t{blk_idx}\t{route}\t{n}\t{h}\t{r}\t{ones}\t{}\t{}\t{}\t{}\t{}\t{}\t{scanned}\t{lazy}\t{}\t{}",
                a.m,a.s,c.m,c.s,local(rs,false).m,u8::from(trusted),u8::from(fa),u8::from(fb));
        }
        blk_idx += 1;
    }
}
"""
)
(src / "bin").mkdir(exist_ok=True)
(src / "bin/heads.rs").write_text(r"""
fn main() {
    mibz2::heads::boundary();
    println!("corpus\tblock\troute\tn\th\tr\tones\tm\ts\tbase_m\tbase_s\traw_m\ttrusted\tscanned\tlazy\tfa\tfb");
    for arg in std::env::args().skip(1) {
        let (name, path) = arg.split_once('=').unwrap();
        mibz2::heads::census(name,&std::fs::read(path).unwrap());
    }
}
""")
env = dict(os.environ, CARGO_PROFILE_DEV_OPT_LEVEL="1", CARGO_PROFILE_DEV_DEBUG="0")
subprocess.run(["cargo", "build", "--locked", "--bin", "heads"], cwd=work, env=env, check=True)
if "--build" not in sys.argv:
    inputs = [*shared.CORPORA, ("distinct", ROOT / "corpora/wikidata-distinct.bz2")]
    subprocess.run([work / "target/debug/heads", *(f"{n}={p}" for n, p in inputs)], check=True)
