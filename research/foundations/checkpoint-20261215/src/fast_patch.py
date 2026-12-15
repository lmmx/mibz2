"""Build a standalone safe Rust transfer patch from the stock OSF file."""
import hashlib,sys,subprocess
from pathlib import Path
file=Path(sys.argv[1])/"src/open/endpoint/out_scratch_flat.rs"
assert hashlib.sha256(file.read_bytes()).hexdigest()=="79596691f0a6d68b93560c0c525348506b224fc4f85abaaf15838f153ee3428c"
p=file.read_text()
a=p.index("        e.node(0, 0);",p.index("    fn induced_out_scratch_flat_with"))
b=p.index("        let (mut remaining, mut steps)",a)
e=p.index("        stats.steps = steps;",b)
old=p[a:b]
p=p[:a]+"""
        let ordered= L::STRIDE==Narrow::STRIDE && ns>0 && n>0 && e.a.len()>=4*most+ns;
        let widest=if ordered{
            let (nodes,w)=ordered_lists(strips_raw,image_order,n,e.a,most);
            e.nodes=nodes;
            stats.open_nodes=nodes as usize-1;
            w
        }else{
"""+old+"""
            widest
        };
"""+p[b:e].replace("        } else {","        } else if ordered { e.ordered_reduce(&mut remaining,&mut steps); } else {")+p[e:]
extra=Path(__file__).with_name("fast.rs").read_text()
if "old_tape" in sys.argv:
    extra=extra[:extra.index("impl FlatSlice<")] +extra[extra.index("impl<L: Links>"):]
    extra=extra.replace("self.tape.put_short(","self.tape.put(")
file.write_text(p+"\n"+extra)
subprocess.run(["rustfmt","--edition","2021",file],check=True)

