"""Offline overlay for Open's narrow flat-tape endpoint. Build on disposable source."""

from pathlib import Path
import sys

where = Path(sys.argv[1]) / "src/open/endpoint/out_scratch_flat.rs"
mode = sys.argv[2]
assert mode in ("base", "hole", "checks", "local", "tests")
if mode == "base":
    sys.exit(0)
p = where.read_text()
l = p.index("    fn induced_out_scratch_flat_with<L: Links>")
r = p.index("\n}\n\nstruct FlatSliceElim", l)
method = p[l:r]
a = method.index("        let mut e = FlatSliceElim::<L>")
b = method.index("        // " + chr(96) + "hdr" + chr(96), a)
new = (
    method[:a]
    + """
        if most>65533 {return None}
        let mut tape=tape;
        let (raw,rest)=arena.split_at_mut(4*(most+1));
        let (a,_) = raw.as_chunks_mut::<4>();
        let (x,y,h,t)=hole_form(strips_raw,image_order,n,a,rest)?;
        stats.spirals=false;
        stats.open_nodes=t;
        let (x,y,h)=hole_reduce(a,x,y,h,n,&mut tape,&mut stats.steps)?;
        let head=hole_release(a,x,y,h,stats.retained as u32) as u32;
        let live_nodes_words=4*(t+1);
"""
    + method[b:]
)
new = new.replace("induced_out_scratch_flat_with<L: Links>", "induced_hole").replace(
    "L::", "Narrow::"
)
new = new.replace("let mut id = Narrow::next(live, 0, 0);", "let mut id = head;")
assert "let mut id = head;" in new
p = p[:r] + "\n\n" + new + p[r:]
call = "self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)"
assert p.count(call) == 1
hcall = "self.induced_hole(ns, n, thin, stats, most, scratch_out)"
if mode in ("hole", "tests"):
    replace = hcall
elif mode in ("checks", "local"):
    replace = (
        """
        let mut other=Kernel::default();
        other.edges.resize(self.edges.len(),0);
        other.edges[..4*ns].copy_from_slice(&self.edges[..4*ns]);
        let mut v=vec![0;scratch_out.len()];
        let backup=other.edges[..4*ns].to_vec();
        let mut info=*stats;
        let ans="""
        + call
        + """;
        let alt=other.induced_hole(ns,n,thin,&mut info,most,&mut v);
        if alt.is_some(){
            assert_eq!(ans,alt);
            assert_eq!(info.steps,stats.steps);
            assert_eq!(info.open_nodes,stats.open_nodes);
            assert_eq!(self.bands.len(),other.bands.len());
            for (a,b) in self.bands.iter().zip(&other.bands){assert_eq!(a.0,b.0)}
            assert_eq!(self.lens,other.lens);
            assert_eq!(self.inline16,other.inline16);
            assert_eq!(self.spelling,other.spelling);
        }
        eprintln!("endpoint {} {} {} {} {} {}",ns,n,stats.open_nodes,stats.steps,stats.retained,alt.is_some() as usize);
        EXTRA
        ans
"""
    )
    extra = ""
    if mode == "local":
        extra = """
        if alt.is_some() {
            use std::{time::Instant,hint::black_box};
            for round in 0..6 {
                for side in [round%2,1-round%2] {
                    let mut elapsed=0;
                    for _ in 0..4{
                        other.edges[..4*ns].copy_from_slice(&backup);
                        let start=Instant::now();
                        other.bands.clear();
                        other.spelling.clear();
                        let r=if side==0{
                            other.induced_out_scratch_flat_with::<Narrow>(ns,n,thin,&mut info,most,&mut v)
                        }else{
                            other.induced_hole(ns,n,thin,&mut info,most,&mut v)
                        };
                        black_box(r.unwrap());
                        black_box(&other);
                        elapsed+=start.elapsed().as_nanos();
                    }
                    eprintln!("local {} {} {} {}",round,side,n,elapsed);
                }
            }
        }
"""
    replace = replace.replace("EXTRA", extra)
p = p.replace(call, replace)
p += "\n" + Path(__file__).with_name("hole.rs").read_text()
where.write_text(p)
